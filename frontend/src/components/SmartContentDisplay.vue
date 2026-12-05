<template>
  <div class="smart-content-display">
    <!-- 内容类型指示器 -->
    <div class="content-type-indicator" v-if="showTypeIndicator && detected.kind !== 'text'">
      <div class="type-badge" :class="`type-${detected.kind}`">
        <i class="type-icon" :class="getTypeIcon(detected.kind)"></i>
        <span class="type-text">{{ getTypeDisplayName(detected.kind) }}</span>
      </div>
    </div>

    <!-- 内容显示区域 -->
    <div class="content-display-area" :class="{
      'is-expanded': isExpanded,
      'has-overlay': shouldShowOverlay !== 'none',
      'overlay-partial': shouldShowOverlay === 'partial',
      'overlay-full': shouldShowOverlay === 'full',
      'scroll-visible': showScrollbar
    }" ref="contentArea" @scroll.passive="handleScroll">
      
      <!-- JSON 内容 -->
      <div v-if="detected.kind === 'json'" class="json-content">
        <div class="content-header">
          <span class="content-label">JSON 数据</span>
          <button class="copy-btn" type="button" @click.stop="emit('copy')" @dblclick.stop title="仅复制">
            <i class="iconfont icon-copy"></i>
          </button>
        </div>
        <pre class="formatted-code" v-bind="presentation"></pre>
      </div>

      <!-- Markdown 内容 -->
      <div v-else-if="detected.kind === 'markdown'" class="markdown-content">
        <div class="content-header">
          <span class="content-label">Markdown 文档</span>
          <div class="markdown-controls">
            <button :class="{ active: markdownViewMode === 'preview' }"
                    type="button" @click.stop="markdownViewMode = 'preview'" @dblclick.stop class="view-btn">预览</button>
            <button :class="{ active: markdownViewMode === 'code' }"
                    type="button" @click.stop="markdownViewMode = 'code'" @dblclick.stop class="view-btn">源码</button>
            <button class="copy-btn" type="button" @click.stop="emit('copy')" @dblclick.stop title="仅复制">
              <i class="iconfont icon-copy"></i>
            </button>
          </div>
        </div>
        <div v-if="markdownViewMode === 'preview'" class="markdown-preview-content" v-bind="presentation"></div>
        <pre v-else class="formatted-code" v-bind="presentation"></pre>
      </div>

      <!-- 代码内容 -->
      <div v-else-if="detected.kind === 'code'" class="code-content">
        <div class="content-header">
          <span class="content-label">{{ codeLabels[detected.language] ?? '代码片段' }}</span>
        </div>
        <pre class="formatted-code" v-bind="presentation"></pre>
      </div>

      <!-- TSV / CSV 内容 -->
      <div v-else-if="detected.kind === 'table'" class="table-content">
        <div class="content-header">
          <span class="content-label">{{ detected.format }} 表格</span>
        </div>
        <div class="table-scroll">
          <table :aria-label="detected.format + ' 表格'">
            <tbody>
              <tr v-for="(row, rowIndex) in detected.rows" :key="rowIndex">
                <td v-for="(cell, columnIndex) in row" :key="columnIndex">{{ cell }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>

      <!-- URL 内容 -->
      <div v-else-if="detected.kind === 'url'" class="url-content">
        <div class="content-header">
          <span class="content-label">链接地址</span>
        </div>
        <div class="url-list">
          <div v-for="(url, index) in detected.links" :key="index" class="url-item">
            <i class="iconfont icon-link"></i>
            <a :href="url.href" target="_blank" rel="noopener noreferrer" class="url-link" @dblclick.stop>{{ url.text }}</a>
          </div>
        </div>
      </div>

      <!-- 邮箱内容 -->
      <div v-else-if="detected.kind === 'email'" class="email-content">
        <div class="content-header">
          <span class="content-label">邮箱地址</span>
        </div>
        <div class="email-list">
          <div v-for="(email, index) in detected.links" :key="index" class="email-item">
            <i class="iconfont icon-mail"></i>
            <a :href="email.href" class="email-link" @dblclick.stop>{{ email.text }}</a>
          </div>
        </div>
      </div>

      <!-- 默认文本内容 -->
      <div v-else class="text-content">
        <p v-if="detected.kind === 'text' && detected.segments" class="text-preview">
          <template v-for="(segment, index) in detected.segments" :key="index">
            <a v-if="segment.href" :href="segment.href" target="_blank" rel="noopener noreferrer"
               class="inline-link" @dblclick.stop>{{ segment.text }}</a>
            <template v-else>{{ segment.text }}</template>
          </template>
        </p>
        <p v-else class="text-preview">{{ currentDisplayContent }}</p>
      </div>
    </div>

    <!-- 展开控制 -->
    <div v-if="shouldShowExpand" class="expand-controls">
      <button class="expand-btn" @click.stop="toggleExpand" :disabled="isLoadingFullContent">
        <span v-if="isLoadingFullContent" class="loading-text">
          <span class="loading-spinner"></span>
          加载中...
        </span>
        <span v-else>
          {{ isExpanded ? '收起内容' : '展开内容' }}
          <i class="expand-icon" :class="{ 'expanded': isExpanded }"></i>
        </span>
      </button>
    </div>

    <!-- 粘性收起按钮 -->
    <div v-if="isExpanded" class="sticky-collapse" :class="{ 'visible': showStickyCollapse }">
      <button class="sticky-collapse-btn" @click.stop="toggleExpand">
        收起内容
        <i class="sticky-collapse-icon"></i>
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onBeforeUnmount, watch } from 'vue';
import hljs from 'highlight.js/lib/core';
import { detectContent, renderMarkdown, type DetectedContent } from '../utils/contentDetector';
import json from 'highlight.js/lib/languages/json';
import sql from 'highlight.js/lib/languages/sql';
import xml from 'highlight.js/lib/languages/xml';
import javascript from 'highlight.js/lib/languages/javascript';
import typescript from 'highlight.js/lib/languages/typescript';
import python from 'highlight.js/lib/languages/python';
import diff from 'highlight.js/lib/languages/diff';
import yaml from 'highlight.js/lib/languages/yaml';
import ini from 'highlight.js/lib/languages/ini';

hljs.registerLanguage('json', json);
hljs.registerLanguage('sql', sql);
hljs.registerLanguage('xml', xml);
hljs.registerLanguage('javascript', javascript);
hljs.registerLanguage('typescript', typescript);
hljs.registerLanguage('python', python);
hljs.registerLanguage('diff', diff);
hljs.registerLanguage('yaml', yaml);
hljs.registerLanguage('ini', ini);

const codeLabels: Record<string, string> = { diff: 'Diff', yaml: 'YAML', toml: 'TOML' };

interface Props {
  content: string;
  showTypeIndicator?: boolean;
  maxHeight?: number;
  autoExpand?: boolean;
  isTruncated?: boolean;
  onLoadFullContent?: () => Promise<string>;
}

const props = withDefaults(defineProps<Props>(), {
  showTypeIndicator: false,
  maxHeight: 300,
  autoExpand: false,
  isTruncated: false
});

const emit = defineEmits<{
  (e: 'copy'): void;
}>();

// 响应式数据
const isExpanded = ref(props.autoExpand && !props.isTruncated);
const isLoadingFullContent = ref(false);
const isRenderingFullContent = ref(false);
const currentDisplayContent = ref(props.content);
const showScrollbar = ref(false);
const contentOverflows = ref(false);
const shouldShowExpand = computed(() => props.isTruncated || contentOverflows.value || isExpanded.value);
const shouldShowOverlay = ref<'none' | 'partial' | 'full'>('none');
const showStickyCollapse = ref(false);
const markdownViewMode = ref<'preview' | 'code'>('preview');
const contentArea = ref<HTMLElement | null>(null);
let progressiveFrame: number | null = null;
let loadVersion = 0;

// 列表截断预览和分帧中的内容可能只有半条链接或半段语法，先显示原文。
const detected = computed(() => detectContent(
  currentDisplayContent.value,
  (!props.isTruncated || isExpanded.value) && !isRenderingFullContent.value,
));

const presentation = computed(() => {
  const result = detected.value;
  const source = currentDisplayContent.value;
  if (result.kind === 'json' || result.kind === 'code') {
    const text = result.kind === 'json' ? result.source : source;
    if (text.length <= 50 * 1024) {
      try {
        return { innerHTML: hljs.highlight(text, { language: result.kind === 'json' ? 'json' : result.language }).value };
      } catch (error) {
        console.warn('语法高亮失败:', error);
      }
    }
    return { textContent: text };
  }

  if (result.kind === 'markdown' && markdownViewMode.value === 'preview') {
    try {
      return { innerHTML: renderMarkdown(result.tokens) };
    } catch (error) {
      console.warn('Markdown 渲染失败:', error);
    }
  }
  return { textContent: source };
});

type ContentKind = DetectedContent['kind'];
const getTypeIcon = (kind: ContentKind) => ({
  json: 'icon-json', markdown: 'icon-text', code: 'icon-code',
  url: 'icon-link', email: 'icon-mail', text: 'icon-text', table: 'icon-text',
})[kind];

const getTypeDisplayName = (kind: ContentKind) => ({
  json: 'JSON', markdown: 'Markdown', code: '代码片段',
  url: 'URL', email: '邮箱', text: '文本', table: '表格',
})[kind];

// 取消下一帧，释放回调持有的原文。
const cancelProgressiveRender = () => {
  if (progressiveFrame !== null) {
    cancelAnimationFrame(progressiveFrame);
    progressiveFrame = null;
  }
  isRenderingFullContent.value = false;
};

// 全文到达后分帧显示大文本，收起时可立即中止。
const updateContentProgressively = (content: string) => {
  if (content.length <= 200 * 1024) {
    currentDisplayContent.value = content;
    return;
  }

  isRenderingFullContent.value = true;
  const chunkSize = 50 * 1024;
  let visibleLength = 0;
  const updateChunk = () => {
    visibleLength = Math.min(visibleLength + chunkSize, content.length);
    currentDisplayContent.value = content.slice(0, visibleLength);
    if (visibleLength < content.length) {
      progressiveFrame = requestAnimationFrame(updateChunk);
    } else {
      progressiveFrame = null;
      isRenderingFullContent.value = false;
    }
  };

  progressiveFrame = requestAnimationFrame(updateChunk);
};

// 收起时恢复列表预览，并忽略任何过期的全文响应。
const resetToPreview = () => {
  loadVersion++;
  cancelProgressiveRender();
  isLoadingFullContent.value = false;
  isExpanded.value = false;
  showStickyCollapse.value = false;
  currentDisplayContent.value = props.content;
  if (contentArea.value) contentArea.value.scrollTop = 0;
};

const toggleExpand = async () => {
  if (isExpanded.value) {
    resetToPreview();
    return;
  }
  if (!props.isTruncated) {
    isExpanded.value = true;
    return;
  }
  if (isLoadingFullContent.value || !props.onLoadFullContent) return;

  const requestVersion = ++loadVersion;
  isLoadingFullContent.value = true;
  try {
    const fullContent = await props.onLoadFullContent();
    if (requestVersion !== loadVersion) return;
    isExpanded.value = true;
    updateContentProgressively(fullContent);
  } catch (error) {
    if (requestVersion === loadVersion) console.error('获取全量内容失败:', error);
  } finally {
    if (requestVersion === loadVersion) {
      isLoadingFullContent.value = false;
    }
  }
};

// 处理滚动
const handleScroll = () => {
  showStickyCollapse.value = isExpanded.value && (contentArea.value?.scrollTop ?? 0) > 100;
};

// DOM 更新后测量显示区域，让短文本的展开按钮和滚动条跟随实际高度。
const measureContent = () => {
  const area = contentArea.value;
  if (!area) return;

  const maxHeight = props.maxHeight;
  const actualHeight = area.scrollHeight;
  contentOverflows.value = actualHeight > maxHeight;
  showScrollbar.value = isExpanded.value && actualHeight > area.clientHeight;

  if (actualHeight > maxHeight * 1.5) {
    shouldShowOverlay.value = 'full';
  } else if (actualHeight > maxHeight) {
    shouldShowOverlay.value = 'partial';
  } else {
    shouldShowOverlay.value = 'none';
  }
};

watch([() => props.content, () => props.isTruncated], ([content, truncated], [, wasTruncated]) => {
  if (truncated || wasTruncated) {
    resetToPreview();
  } else {
    currentDisplayContent.value = content;
  }
});

watch([presentation, isExpanded, () => props.maxHeight], measureContent, { flush: 'post' });
onMounted(measureContent);

// 虚拟列表卸载卡片时取消分帧，并丢弃尚未返回的全文。
onBeforeUnmount(() => {
  loadVersion++;
  cancelProgressiveRender();
});
</script>

<style scoped>
/* 引入自定义highlight.js样式 */
@import '../assets/styles/highlight.css';

.smart-content-display {
  width: 100%;
  position: relative;
}

/* 类型指示器 */
.content-type-indicator {
  margin-bottom: 8px;
}

.type-badge {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 4px 8px;
  border-radius: 6px;
  font-size: 11px;
  font-weight: 500;
  background: var(--type-bg, #f1f5f9);
  color: var(--type-color, #64748b);
  border: 1px solid var(--type-border, #e2e8f0);
}

.type-badge.type-json {
  background: #fef3c7;
  color: #d97706;
  border-color: #fbbf24;
}

.type-badge.type-code {
  background: #e6fffa;
  color: #319795;
  border-color: #81e6d9;
}

.type-badge.type-url {
  background: #f0fff4;
  color: #38a169;
  border-color: #9ae6b4;
}

.type-badge.type-email {
  background: #faf5ff;
  color: #805ad5;
  border-color: #c4b5fd;
}

.type-badge.type-markdown {
  background: #fef7ff;
  color: #a21caf;
  border-color: #d8b4fe;
}

/* 内容显示区域 */
.content-display-area {
  position: relative;
  border-radius: 8px;
  border: 1px solid var(--border-color, #e2e8f0);
  background: var(--content-bg, #ffffff);
  overflow: hidden;
  transition: all 0.3s ease;
}

.content-display-area:not(.is-expanded) {
  max-height: 300px;
  overflow: hidden;
}

.content-display-area.is-expanded {
  max-height: 500px;
  overflow-y: auto;
}

.content-display-area.scroll-visible {
  scrollbar-width: thin;
  scrollbar-color: var(--scrollbar-thumb, #cbd5e1) var(--scrollbar-track, #f1f5f9);
}

.content-display-area.scroll-visible::-webkit-scrollbar {
  width: 6px;
}

.content-display-area.scroll-visible::-webkit-scrollbar-track {
  background: var(--scrollbar-track, #f1f5f9);
  border-radius: 3px;
}

.content-display-area.scroll-visible::-webkit-scrollbar-thumb {
  background: var(--scrollbar-thumb, #cbd5e1);
  border-radius: 3px;
}

/* 遮罩效果 */
.content-display-area:not(.is-expanded).has-overlay.overlay-full::after {
  content: '';
  position: absolute;
  bottom: 0;
  left: 0;
  right: 0;
  height: 60px;
  background: linear-gradient(to top, var(--content-bg, #ffffff) 60%, transparent);
  pointer-events: none;
  z-index: 2;
}

.content-display-area:not(.is-expanded).has-overlay.overlay-partial::after {
  content: '';
  position: absolute;
  bottom: 0;
  left: 0;
  right: 0;
  height: 30px;
  background: linear-gradient(to top, var(--content-bg, #ffffff) 30%, transparent);
  opacity: 0.7;
  pointer-events: none;
  z-index: 2;
}

/* 内容头部 */
.content-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 8px 12px;
  background: #f8fafc;
  border-bottom: 1px solid #e2e8f0;
}

.content-label {
  font-size: 12px;
  font-weight: 500;
  color: #64748b;
}

.table-scroll {
  overflow-x: auto;
  padding: 8px 12px;
}

.table-scroll table {
  border-collapse: collapse;
  font-size: 13px;
  color: var(--text-primary, #2d3748);
}

.table-scroll td {
  border: 1px solid var(--border-color, #e2e8f0);
  padding: 4px 8px;
  min-width: 3em;
  max-width: 20em;
  vertical-align: top;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  user-select: text;
}

.markdown-controls {
  display: flex;
  align-items: center;
  gap: 6px;
}

.view-btn {
  padding: 4px 8px;
  border: 1px solid #e2e8f0;
  background: transparent;
  color: #64748b;
  cursor: pointer;
  font-size: 11px;
  border-radius: 4px;
  transition: all 0.2s ease;
}

.view-btn.active {
  background: #2c7a7b;
  color: #ffffff;
  border-color: #2c7a7b;
}

.copy-btn {
  padding: 4px 8px;
  border: none;
  background: transparent;
  color: #64748b;
  cursor: pointer;
  border-radius: 4px;
  font-size: 12px;
  transition: all 0.2s ease;
}

.copy-btn:hover {
  background: #e2e8f0;
  color: #1e293b;
}

/* 格式化代码 */
.formatted-code {
  margin: 0;
  padding: 12px;
  font-family: 'Consolas', 'Monaco', 'Courier New', monospace;
  font-size: 13px;
  line-height: 1.5;
  white-space: pre-wrap;
  word-break: break-word;
  background: transparent;
  overflow-x: auto;
  /* 允许文本选择 */
  -webkit-user-select: text;
  -moz-user-select: text;
  -ms-user-select: text;
  user-select: text;
  /* 额外的文本选择优化 */
  -webkit-touch-callout: text;
  -webkit-user-drag: none;
}

/* 确保格式化代码内的所有元素都支持文本选择 */
.formatted-code * {
  -webkit-user-select: text !important;
  -moz-user-select: text !important;
  -ms-user-select: text !important;
  user-select: text !important;
}

/* JSON、Markdown、代码 内容 */
.json-content,
.markdown-content,
.code-content {
  background: #f8fafc;
}

/* Markdown 预览 */
.markdown-preview-content {
  padding: 12px;
  background: #ffffff;
  max-height: 300px;
  overflow-y: auto;
  /* 允许文本选择 */
  -webkit-user-select: text;
  -moz-user-select: text;
  -ms-user-select: text;
  user-select: text;
}

/* Markdown 预览内容样式 */
.markdown-preview-content h1,
.markdown-preview-content h2,
.markdown-preview-content h3,
.markdown-preview-content h4,
.markdown-preview-content h5,
.markdown-preview-content h6 {
  margin-top: 16px;
  margin-bottom: 8px;
  font-weight: 600;
  color: #1f2937;
}

.markdown-preview-content h1 { font-size: 1.5em; }
.markdown-preview-content h2 { font-size: 1.3em; }
.markdown-preview-content h3 { font-size: 1.2em; }
.markdown-preview-content h4 { font-size: 1.1em; }

.markdown-preview-content p {
  margin-bottom: 8px;
  line-height: 1.6;
}

.markdown-preview-content ul,
.markdown-preview-content ol {
  margin-bottom: 8px;
  padding-left: 20px;
}

.markdown-preview-content li {
  margin-bottom: 4px;
}

.markdown-preview-content blockquote {
  margin: 8px 0;
  padding: 8px 12px;
  border-left: 4px solid #e5e7eb;
  background: #f9fafb;
  color: #6b7280;
}

.markdown-preview-content code {
  background: #f3f4f6;
  padding: 2px 4px;
  border-radius: 3px;
  font-family: 'Consolas', 'Monaco', 'Courier New', monospace;
  font-size: 0.9em;
}

.markdown-preview-content pre {
  background: #f8fafc;
  padding: 12px;
  border-radius: 6px;
  overflow-x: auto;
  margin: 8px 0;
}

.markdown-preview-content pre code {
  background: none;
  padding: 0;
}

/* URL 和邮箱内容 */
.url-content,
.email-content {
  padding: 12px;
}

.url-list,
.email-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.url-item,
.email-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px;
  background: #f8fafc;
  border-radius: 6px;
  border: 1px solid #e2e8f0;
}

.url-link,
.email-link,
.inline-link {
  color: #2563eb;
  text-decoration: none;
  word-break: break-all;
}

.url-link,
.email-link {
  font-size: 13px;
}

.url-link:hover,
.email-link:hover,
.inline-link:hover {
  text-decoration: underline;
}

/* 默认文本内容 */
.text-content {
  padding: 12px;
}

.text-preview {
  font-size: 14px;
  color: var(--text-primary, #2d3748);
  line-height: 1.7;
  white-space: pre-wrap;
  word-break: break-word;
  margin: 0;
  /* 允许文本选择 */
  -webkit-user-select: text;
  -moz-user-select: text;
  -ms-user-select: text;
  user-select: text;
}

/* 展开控制 */
.expand-controls {
  display: flex;
  justify-content: center;
  padding-top: 10px;
  opacity: 1;
  transition: opacity 0.3s ease;
}

.expand-btn {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--text-secondary, #64748b);
  background: rgba(255, 255, 255, 0.9);
  border: 1px solid var(--border-color, #e2e8f0);
  border-radius: 16px;
  padding: 5px 14px;
  cursor: pointer;
  transition: all 0.2s ease;
  box-shadow: 0 2px 6px rgba(0, 0, 0, 0.05);
  z-index: 2;
  position: relative;
}

.expand-btn:hover:not(:disabled) {
  color: var(--text-primary, #1e293b);
  background: var(--button-hover-bg, #f1f5f9);
  border-color: var(--border-hover-color, #cbd5e1);
  box-shadow: 0 3px 8px rgba(0, 0, 0, 0.08);
}

.expand-btn:disabled {
  opacity: 0.7;
  cursor: not-allowed;
}

.loading-text {
  display: flex;
  align-items: center;
  gap: 6px;
}

.loading-spinner {
  width: 12px;
  height: 12px;
  border: 2px solid rgba(0, 0, 0, 0.2);
  border-top-color: var(--text-secondary, #64748b);
  border-radius: 50%;
  animation: spin 1s linear infinite;
}

.expand-icon {
  display: inline-block;
  width: 12px;
  height: 12px;
  background: currentColor;
  mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Cpath d='M7 10l5 5 5-5z'/%3E%3C/svg%3E") no-repeat center;
  -webkit-mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Cpath d='M7 10l5 5 5-5z'/%3E%3C/svg%3E") no-repeat center;
  mask-size: contain;
  -webkit-mask-size: contain;
  transition: transform 0.3s ease;
}

.expand-icon.expanded {
  transform: rotate(180deg);
}

/* 粘性收起按钮 */
.sticky-collapse {
  position: sticky;
  bottom: 15px;
  display: flex;
  justify-content: center;
  width: 100%;
  z-index: 10;
  pointer-events: none;
  opacity: 0;
  transform: translateY(10px);
  transition: opacity 0.3s ease, transform 0.3s ease;
  margin-top: -30px;
  padding-bottom: 10px;
}

.sticky-collapse.visible {
  opacity: 1;
  transform: translateY(0);
  pointer-events: auto;
}

.sticky-collapse-btn {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: #fff;
  background: rgba(44, 122, 123, 0.85);
  border: none;
  border-radius: 18px;
  padding: 6px 18px;
  cursor: pointer;
  transition: all 0.2s ease;
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.15);
  backdrop-filter: blur(4px);
}

.sticky-collapse-btn:hover {
  background: var(--primary-color, #2c7a7b);
  box-shadow: 0 5px 15px rgba(0, 0, 0, 0.2);
}

.sticky-collapse-icon {
  display: inline-block;
  width: 12px;
  height: 12px;
  background: currentColor;
  mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Cpath d='M7 14l5-5 5 5z'/%3E%3C/svg%3E") no-repeat center;
  -webkit-mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Cpath d='M7 14l5-5 5 5z'/%3E%3C/svg%3E") no-repeat center;
  mask-size: contain;
  -webkit-mask-size: contain;
}

/* 响应式设计 */
@media (max-width: 768px) {
  .formatted-code {
    font-size: 12px;
  }
  
  .content-header {
    padding: 6px 10px;
  }
  
  .view-btn,
  .copy-btn {
    font-size: 10px;
    padding: 3px 6px;
  }
}
</style>
