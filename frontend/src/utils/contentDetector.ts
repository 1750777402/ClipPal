import LinkifyIt from 'linkify-it';
import { applyEdits, format } from 'jsonc-parser';
import { Marked, type TokensList } from 'marked';
import DOMPurify from 'dompurify';
import Papa from 'papaparse';
import { isCollection, isMap, isScalar, isSeq, parseAllDocuments } from 'yaml';
import { parse as parseToml } from 'smol-toml';

/** 文本片段保留原文，只有经过校验的地址才附带跳转目标。 */
export type TextSegment = { text: string; href?: string };
type TextLink = Required<TextSegment>;

export type DetectedContent =
  | { kind: 'text'; segments?: TextSegment[] }
  | { kind: 'url' | 'email'; links: TextLink[] }
  | { kind: 'json'; source: string }
  | { kind: 'code'; language: string }
  | { kind: 'table'; format: 'TSV' | 'CSV'; rows: string[][] }
  | { kind: 'markdown'; tokens: TokensList };

const linkify = new LinkifyIt().set({ fuzzyIP: false });
const plainText: DetectedContent = { kind: 'text' };
const maxDetectionLength = 128 * 1024;
const maxJsonFormatLength = 8 * 1024;
const maxCodeSampleLength = 4096;
const maxTableCells = 3000;
const markdownBlocks = new Set(['heading', 'table', 'list', 'blockquote', 'code', 'hr']);
const markdownInlines = new Set(['strong', 'em', 'del', 'codespan', 'image']);

const entities: Record<string, string> = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' };
const escapeHtml = (text: string) => text.replace(/[&<>"']/g, char => entities[char]!);

/** 链接点击只接受 HTTP、HTTPS 和邮件地址。 */
function linkTarget(value: string): string | undefined {
  if (!/^(https?:\/\/[^/\\\s]|mailto:)/i.test(value)) return;
  try {
    const address = new URL(value);
    if (address.protocol === 'mailto:') return address.pathname.includes('@') ? address.href : undefined;
    if (address.hostname && !address.username && !address.password) return address.href;
  } catch {
    // 格式错误时将原文保留为文本。
  }
}

const markdown = new Marked({
  breaks: true,
  gfm: true,
  renderer: {
    // 卡片预览只显示图片替代文本和 HTML 源码，避免预览触发外部资源请求。
    image: ({ text }) => escapeHtml(text),
    html: ({ text }) => escapeHtml(text),
    link({ href, tokens }) {
      const label = this.parser.parseInline(tokens);
      const target = linkTarget(href);
      return target
        ? '<a href="' + escapeHtml(target) + '" target="_blank" rel="noopener noreferrer">' + label + '</a>'
        : label;
    },
  },
});

/** 复用识别时的 Markdown token，切换到预览时直接渲染。 */
export function renderMarkdown(tokens: TokensList): string {
  return DOMPurify.sanitize(markdown.parser(tokens), { ADD_ATTR: ['target'] });
}

/** 正则只筛选值得解析的文本，是否展示为 Markdown 由语法 token 决定。 */
function detectMarkdown(text: string, includeInline: boolean): TokensList | undefined {
  const blockMarker = /^[ \t]{0,3}(?:#{1,6}\s|>|[-+*]\s|\d+[.)]\s|[-*_=~\x60]{3,})|\|[ \t]*:?-{3,}/m;
  if (!blockMarker.test(text) && !(includeInline && /[*_~\x60]|\]\(/.test(text))) return;
  try {
    const tokens = markdown.lexer(text);
    if (tokens.some(token => markdownBlocks.has(token.type))) return tokens;
    if (includeInline && tokens.some(token => token.type === 'paragraph' && token.tokens?.some(
      inline => markdownInlines.has(inline.type) || (inline.type === 'link' && inline.raw.startsWith('[')),
    ))) return tokens;
  } catch {
    // 解析无法完成时回退到源码展示。
  }
}

/** 只用明确语法选择高亮语言，避免对普通句子逐语言试跑。 */
function detectCodeLanguage(text: string): string | undefined {
  const sample = text.slice(0, maxCodeSampleLength);
  if (/^<\?xml\b/i.test(sample)) return 'xml';
  if (/^<!doctype\s+html\b|^<[a-z][\w:-]*(?:\s[^<>]*)?\/?>/i.test(sample)) return 'html';
  if (/^(?:SELECT\b[\s\S]+\bFROM\b|INSERT\s+INTO\b|UPDATE\s+\S+\s+SET\b|DELETE\s+FROM\b|CREATE\s+TABLE\b)/i.test(sample)) return 'sql';
  if (/^(?:async\s+)?def\s+\w+\s*\([^)]*\)\s*:|^from\s+[\w.]+\s+import\s+\w+/m.test(sample)) return 'python';
  if (/^(?:export\s+)?(?:interface\s+\w+\s*(?:extends[^{]+)?\{|type\s+\w+\s*=)/m.test(sample)) return 'typescript';
  if (/^(?:export\s+)?(?:(?:const|let|var)\s+[$\w]+\s*=|(?:async\s+)?function\s+[$\w]+\s*\(|class\s+[$\w]+[^{]*\{|import\s+.+\s+from\s+['"])/m.test(sample)) return 'javascript';
}

/** 同时检查补丁标记和变更行，避免普通的加减号列表被识别成 Diff。 */
function isDiff(text: string): boolean {
  const hasHunk = /^@@ -\d+(?:,\d+)? \+\d+(?:,\d+)? @@[^\n]*\r?$/m.test(text);
  const hasChange = /^(?:\+(?!\+\+ )|-(?!-- ))[^\n]*$/m.test(text);
  if (hasHunk && hasChange) return true;
  if (/^\*{15}\r?$/m.test(text) && /^\*\*\* \d+(?:,\d+)? \*{4}\r?$/m.test(text)
    && /^--- \d+(?:,\d+)? -{4}\r?$/m.test(text)) return true;
  return /^diff --git \S/m.test(text)
    && /^(?:GIT binary patch\r?$|Binary files .+ differ\r?$|rename (?:from|to) .+|(?:old|new) mode [0-7]+[ \t]*\r?$)/m.test(text);
}

/** 先查找配置语法，再用解析器确认结构。预览直接使用原始文本。 */
function detectConfigLanguage(text: string): 'yaml' | 'toml' | undefined {
  const hasAssignment = /^[ \t]*[\w."' -]+[ \t]*=/m.test(text);
  const hasSection = /^[ \t]*\[\[?[^\]\r\n]+\]\]?[ \t]*(?:#.*)?\r?$/m.test(text);
  if (hasSection || hasAssignment) {
    try {
      if (Object.keys(parseToml(text)).length > 0) return 'toml';
    } catch {
      // 解析失败时继续判断其他格式。
    }
  }

  const hasDocumentMarker = /^(?:%YAML[ \t]|---[ \t]*(?:#.*)?\r?$)/m.test(text);
  const hasMapping = /^(?:[ \t]*-[ \t]+|[ \t]*)[^:\r\n]+:(?=[ \t]|\r?$)/m.test(text);
  if (!hasMapping && !hasDocumentMarker) return;
  try {
    const documents = parseAllDocuments(text);
    // 检查语法树即可，避免为预览展开 YAML 别名。
    const isStructured = documents.some(({ contents }) => {
      if (hasDocumentMarker && isCollection(contents)) return true;
      if (isSeq(contents)) return contents.items.some(isMap);
      if (!isMap(contents)) return false;
      return contents.items.length > 1 || contents.items.some(({ value }) =>
        isCollection(value) || (isScalar(value) && (value.type === 'BLOCK_FOLDED' || value.type === 'BLOCK_LITERAL')),
      );
    });
    if (isStructured && documents.every(document => !document.errors.length)) return 'yaml';
  } catch {
    // 结构无法解析时保留普通预览。
  }
}

/** 校验多行的列数，保留前导零、引号内逗号和换行。 */
function detectTable(content: string): DetectedContent | undefined {
  if (!/[\r\n]/.test(content)) return;
  for (const [delimiter, format] of [['\t', 'TSV'], [',', 'CSV']] as const) {
    if (!content.includes(delimiter)) continue;
    const { data: rows, errors } = Papa.parse<string[]>(content, { delimiter, skipEmptyLines: true });
    const columns = rows[0]?.length ?? 0;
    if (errors.length || rows.length < 2 || columns < 2 || rows.length * columns > maxTableCells) continue;
    if (rows.every(row => row.length === columns)) return { kind: 'table', format, rows };
  }
}

/** 纯地址沿用专用卡片，混合内容按链接位置切片，保留标点、换行和备注。 */
function detectLinks(content: string): DetectedContent {
  const matches = linkify.pretest(content) ? linkify.match(content) : null;

  const links: TextLink[] = [];
  const segments: TextSegment[] = [];
  let offset = 0;
  let onlyLinks = true;
  for (const match of matches ?? []) {
    const href = linkTarget(match.url);
    if (!href) continue;
    const preceding = content.slice(offset, match.index);
    if (preceding) {
      if (preceding.trim()) onlyLinks = false;
      segments.push({ text: preceding });
    }
    const link = { text: match.raw, href };
    links.push(link);
    segments.push(link);
    offset = match.lastIndex;
  }
  if (!links.length) {
    // 支持识别库未匹配的独立地址，例如带端口的 IPv6 URL。
    const text = content.trim();
    const href = /^https?:\/\/[^\s]+$/i.test(text) ? linkTarget(text) : undefined;
    return href ? { kind: 'url', links: [{ text, href }] } : plainText;
  }

  const trailing = content.slice(offset);
  if (trailing) segments.push({ text: trailing });
  if (onlyLinks && !trailing.trim()) {
    if (links.every(link => link.href.startsWith('mailto:'))) return { kind: 'email', links };
    if (links.every(link => !link.href.startsWith('mailto:'))) return { kind: 'url', links };
  }
  return { kind: 'text', segments };
}

/** 对完整且长度可控的文本做展示识别。截断和超长内容直接显示纯文本。 */
export function detectContent(content: string, complete: boolean): DetectedContent {
  if (!complete || content.length > maxDetectionLength) return plainText;
  const text = content.trim();
  if (!text) return plainText;

  if (text.startsWith('{') || text.startsWith('[')) {
    try {
      JSON.parse(text);
      // 只修改空白，不通过 JS 对象重新序列化，保留大整数和重复字段。
      const source = text.length <= maxJsonFormatLength
        ? applyEdits(text, format(text, undefined, { tabSize: 2, insertSpaces: true }))
        : text;
      return { kind: 'json', source };
    } catch {
      // 非完整 JSON 继续按普通内容判断。
    }
  }

  const language = detectCodeLanguage(text);
  if (language === 'html' || language === 'xml') return { kind: 'code', language };
  if (isDiff(text)) return { kind: 'code', language: 'diff' };
  const configLanguage = !language && detectConfigLanguage(text);
  if (configLanguage) return { kind: 'code', language: configLanguage };
  const tokens = detectMarkdown(text, !language);
  if (tokens) return { kind: 'markdown', tokens };
  if (language) return { kind: 'code', language };
  return detectTable(content) ?? detectLinks(content);
}
