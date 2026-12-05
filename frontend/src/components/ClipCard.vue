<template>
    <div class="clip-card" :class="{'is-pinned': record.pinned_flag}"
        :data-type="record.type" :data-item-id="record.id" @dblclick="!record.download_name && handleCardDoubleClick()">
        <div class="card-header">
            <div class="card-left">
                <div class="card-type">
                    <i v-if="folderOnly" class="folder-icon" aria-hidden="true"></i>
                    <i v-else-if="videoOnly" class="video-icon" aria-hidden="true"></i>
                    <i v-else class="iconfont" :class="getTypeIcon" aria-hidden="true"></i>
                    <span class="type-text">{{ getTypeTitle }}</span>
                </div>
                <span v-if="syncLabel" class="sync-dot" :data-status="syncStatus ?? 'skipped'"
                    role="img" :aria-label="syncLabel" :title="syncLabel"></span>
                <ClipRecordTime v-if="!record.download_name" class="time-text" :timestamp="record.created" />
            </div>
            <div v-if="!record.download_name" class="card-actions" @click.stop @dblclick.stop>
                <!-- 图片预览按钮 - 排在最前面 -->
                <button v-if="record.type === 'Image'" class="action-btn preview-btn" @click.stop="handleImagePreview" title="预览图片">
                    <i class="iconfont icon-yulan"></i>
                </button>
                <button class="action-btn pin-btn" :class="{ 'is-pinned': record.pinned_flag }"
                    @click.stop="handlePin" :title="record.pinned_flag ? '取消置顶' : '置顶'">
                    <i class="iconfont" :class="record.pinned_flag ? 'icon-dingzhu' : 'icon-weizhiding'"></i>
                </button>
                <button class="action-btn" @click.stop="handleCopyOnly" title="仅复制">
                    <i class="iconfont icon-copy"></i>
                </button>
                <button class="action-btn" @click.stop="handleDelete" title="删除">
                    <i class="iconfont icon-delete"></i>
                </button>
                <button v-if="record.type === 'Image'" class="action-btn" @click.stop="handleSaveAs" title="另存为">
                    <i class="iconfont icon-lingcunwei"></i>
                </button>
            </div>
        </div>

        <div class="card-content">
            <div v-if="record.download_name" class="download-name" :title="record.download_name">
                {{ record.download_name }}
            </div>

            <!-- 文本类型 - 使用智能内容显示 -->
            <template v-else-if="record.type === 'Text'">
                <SmartContentDisplay 
                    :content="record.content"
                    :show-type-indicator="false"
                    :max-height="300"
                    :is-truncated="record.content_truncated || false"
                    :on-load-full-content="loadFullContentForDisplay"
                    @copy="handleCopyOnly"
                />
            </template>

            <!-- 图片类型 -->
            <template v-else-if="record.type === 'Image'">
                <div class="image-container" ref="imageContainer">
                    <!-- 已加载的图片 -->
                    <img v-if="imageProtocolUrl && !imageError"
                         :src="imageProtocolUrl"
                         class="image-preview"
                         @error="handleImageError" />
                    
                    <!-- 加载中状态 -->
                    <div v-else-if="isLoadingImage || (!shouldLoadImage && !imageError)" class="image-placeholder" @click="loadImage">
                        <div v-if="isLoadingImage" class="placeholder-spinner"></div>
                        <i v-else class="iconfont icon-image placeholder-icon"></i>
                        <span class="loading-text">{{ getImageLoadingText }}</span>
                        <div v-if="record.image_info" class="image-meta">
                            {{ formatFileSize(record.image_info.size) }}
                        </div>
                    </div>
                    
                    <!-- 错误状态 -->
                    <div v-if="imageError" class="image-error">
                        <i class="iconfont icon-tishi"></i>
                        <span class="error-text">图片加载失败</span>
                        <button class="retry-btn" @click="retryLoadImage">重试</button>
                    </div>
                    
                </div>
            </template>

            <!-- 文件类型 -->
            <template v-else-if="record.type === 'File'">
                <div class="file-content">
                    <div class="file-list">
                        <div v-for="(file, index) in fileList" :key="file.resource_id ?? index"
                            class="file-item" :data-tone="file.tone">
                            <div class="file-icon-wrapper" aria-hidden="true">
                                <i v-if="file.isFolder" class="folder-icon"></i>
                                <i v-else-if="file.icon === 'video-icon'" class="video-icon"></i>
                                <i v-else class="iconfont" :class="file.icon"></i>
                            </div>
                            <div class="file-info">
                                <span class="file-name" :title="file.path">{{ file.path }}</span>
                                <span class="file-meta">
                                    <span class="file-format" :title="file.label">{{ file.label }}</span>
                                    <span v-if="file.size === -1" class="file-status file-missing">资源不存在</span>
                                    <span v-else-if="file.size === -2" class="file-status file-error">无法读取</span>
                                    <span v-else-if="!file.isFolder && file.size !== undefined">{{ formatFileSize(file.size) }}</span>
                                </span>
                            </div>
                            <button v-if="fileList.length > 1 && file.resource_id" class="single-copy-btn"
                                @click.stop="handleCopySingleFile(file.resource_id)" @dblclick.stop
                                :title="file.isFolder ? '仅复制此文件夹' : '仅复制此文件'">
                                {{ file.isFolder ? '仅复制此文件夹' : '仅复制此文件' }}
                            </button>
                        </div>
                    </div>
                    <div class="file-count" v-if="fileList.length > 1">
                        {{ fileCountLabel }}
                    </div>
                </div>
            </template>

            <!-- JSON内容 -->
            <template v-else-if="record.type === 'JSON'">
                <div class="json-content">
                    <div class="content-icon">
                        <i class="iconfont icon-json"></i>
                    </div>
                    <pre class="json-preview">{{ formatJSON(record.content) }}</pre>
                </div>
            </template>

            <!-- 代码内容 -->
            <template v-else-if="record.type === 'Code'">
                <SmartContentDisplay 
                    :content="record.content" 
                    :show-type-indicator="false"
                    :max-height="300"
                    @copy="handleCopyOnly"
                />
            </template>

            <!-- 默认内容 -->
            <template v-else>
                <div class="default-content">
                    <div class="content-icon">
                        <i class="iconfont icon-default"></i>
                    </div>
                    <p class="text-preview">{{ record.content }}</p>
                </div>
            </template>
        </div>
    </div>

    <!-- 挂载到窗口根部，避免虚拟列表的 transform 和层叠顺序遮挡弹窗。 -->
    <Teleport to="body">
        <div v-if="showConfirm" class="confirm-mask" @click.self="cancelDelete" @keydown.esc.stop="cancelDelete">
            <div class="confirm-dialog delete-dialog" role="alertdialog" aria-modal="true" aria-label="删除记录">
                <div class="confirm-title">删除这条记录？</div>
                <div class="confirm-actions">
                    <button ref="cancelDeleteButton" class="confirm-btn confirm-cancel" type="button"
                        :disabled="deleting" @click="cancelDelete">取消</button>
                    <button class="confirm-btn delete-confirm" type="button" :disabled="deleting"
                        @click="confirmDelete">{{ deleting ? '删除中…' : '删除' }}</button>
                </div>
            </div>
        </div>
    </Teleport>

    <!-- 自动粘贴警告对话框 -->
    <template v-if="showAutoPasteWarning">
        <div class="confirm-mask" @click.self="cancelAutoPaste">
            <div class="confirm-dialog auto-paste-warning-dialog">
                <div class="warning-header">
                    <div class="warning-icon">⚠️</div>
                    <div class="warning-title">自动粘贴提醒</div>
                </div>
                <div class="warning-content">
                    <p class="warning-description">您即将使用自动粘贴功能，请注意：</p>
                    <ul class="warning-list">
                        <li>某些应用可能自定义了Ctrl+V快捷键</li>
                        <li>在这些应用中使用自动粘贴可能触发意外操作</li>
                        <li>可根据实际使用情况选择是否开启自动粘贴</li>
                    </ul>
                    <p class="warning-question">是否继续使用自动粘贴？</p>
                </div>
                <div class="confirm-actions">
                    <button class="confirm-btn confirm-cancel" @click="cancelAutoPaste">仅复制</button>
                    <button class="confirm-btn confirm-ok" @click="confirmAutoPaste">继续粘贴</button>
                </div>
            </div>
        </div>
    </template>
</template>

<script setup lang="ts">
// 单条历史记录卡片。列表先展示轻量数据，图片和长文本按需加载。
import { ref, computed, nextTick, onMounted, onUnmounted } from 'vue';
import { convertFileSrc } from '@tauri-apps/api/core';
import ClipRecordTime from './ClipRecordTime.vue';
import SmartContentDisplay from './SmartContentDisplay.vue';
import { apiInvoke, clipApi, settingsApi, isSuccess } from '../utils/api';

// 导入全局类型
import type { CardSyncStatus, ClipRecord, FileInfo } from '../types/global';

// 组件 props 定义

const props = defineProps<{
    record: ClipRecord;
    isMobile: boolean;
    syncStatus?: CardSyncStatus;
    syncEnabled?: boolean;
}>();

const emit = defineEmits<{
    (e: 'click', record: ClipRecord): void;
    (e: 'copy', record: ClipRecord): void;
    (e: 'delete', record: ClipRecord): void;
    (e: 'pin', record: ClipRecord): void;
}>();

const isImageLoaded = ref(false);
const imageError = ref(false);
const showConfirm = ref(false);
const cancelDeleteButton = ref<HTMLButtonElement | null>(null);
const deleting = ref(false);
const showAutoPasteWarning = ref(false);

// 图片懒加载相关状态
const imageProtocolUrl = ref<string>('');
const isLoadingImage = ref(false);
const shouldLoadImage = ref(false);
const imageContainer = ref<HTMLElement | null>(null);
const intersectionObserver = ref<IntersectionObserver | null>(null);
let imageCleanupTimer: ReturnType<typeof setTimeout> | null = null;

// showMessageBar 现在通过全局错误处理器自动处理，不需要手动注入

/** 取消尚未执行的图片内存回收，避免重新进入视口时图片被清空。 */
const clearPendingImageCleanup = () => {
    if (imageCleanupTimer) {
        clearTimeout(imageCleanupTimer);
        imageCleanupTimer = null;
    }
};

/** 提前 200px 视为接近视口，让图片加载与回收留有缓冲。 */
const isImageContainerNearViewport = () => {
    if (!imageContainer.value) {
        return false;
    }

    const preloadMargin = 200;
    const rect = imageContainer.value.getBoundingClientRect();
    return rect.bottom >= -preloadMargin && rect.top <= window.innerHeight + preloadMargin;
};

// 清理图片内存
const clearImageMemory = () => {
    if (imageProtocolUrl.value) {
        // 清空图片URL，让浏览器释放内存
        imageProtocolUrl.value = '';
        isImageLoaded.value = false;
        shouldLoadImage.value = false;
        console.log('清理图片内存:', props.record.id);
    }
};

// 懒加载图片（仅使用asset协议，专注性能）
const loadImage = async () => {
    if (isLoadingImage.value || props.record.type !== 'Image') {
        return;
    }

    // 已经有一张可用图片时不重复请求，错误态允许重试。
    if (imageProtocolUrl.value && !imageError.value) {
        return;
    }

    clearPendingImageCleanup();
    isLoadingImage.value = true;
    imageError.value = false;

    try {
        // 获取图片文件路径并转换为asset协议URL
        const pathResponse = await clipApi.getImagePath(props.record.id);
        if (isSuccess(pathResponse) && pathResponse.data) {
            imageProtocolUrl.value = convertFileSrc(pathResponse.data.file_path) || pathResponse.data.protocol_url;
            isImageLoaded.value = true;
        } else {
            imageError.value = true;
        }
    } catch (error) {
        console.error('加载图片失败:', error);
        imageError.value = true;
    } finally {
        isLoadingImage.value = false;
    }
};

// 触发图片加载（可见时或用户交互时）
const triggerImageLoad = () => {
    if (!shouldLoadImage.value && props.record.type === 'Image') {
        shouldLoadImage.value = true;
        loadImage();
    }
};

// 检查是否需要显示自动粘贴提示
const checkFirstAutoPasteUsage = () => {
    const hasShownWarning = localStorage.getItem('auto_paste_warning_shown');
    if (!hasShownWarning) {
        showAutoPasteWarning.value = true;
        return false; // 需要等待用户确认
    }
    return true;
};

// 确认使用自动粘贴
const confirmAutoPaste = async () => {
    localStorage.setItem('auto_paste_warning_shown', 'true');
    showAutoPasteWarning.value = false;
    
    // 继续执行自动粘贴
    const response = await clipApi.copyRecord(props.record.id);
    if (isSuccess(response)) {
        emit('click', props.record);
    }
    // 错误处理由全局错误处理器自动处理
};

// 取消自动粘贴，只复制
const cancelAutoPaste = async () => {
    localStorage.setItem('auto_paste_warning_shown', 'true');
    showAutoPasteWarning.value = false;
    await handleCopyOnly();
};

// 双击卡片触发复制和自动粘贴
const handleCardDoubleClick = async () => {
    // 检查自动粘贴设置
    const settingsResponse = await settingsApi.loadSettings();
    if (isSuccess(settingsResponse)) {
        const settings = settingsResponse.data;
        if (settings.auto_paste === 1) {
            // 如果开启了自动粘贴，检查是否需要显示首次使用提示
            if (!checkFirstAutoPasteUsage()) {
                // 需要显示提示框，等待用户确认
                return;
            }
        }
    }

    const response = await clipApi.copyRecord(props.record.id);
    if (isSuccess(response)) {
        emit('click', props.record);
    }
    // 错误处理由全局错误处理器自动处理
};

// 复制按钮只复制，不触发自动粘贴
const handleCopyOnly = async () => {
    await clipApi.copyRecordNoPaste(props.record.id);
    // 错误处理由全局错误处理器自动处理
};

// 展开时按记录 ID 读取全文，由展示组件管理全文的生命周期。
const loadFullContentForDisplay = async (): Promise<string> => {
    const response = await apiInvoke<{ content: string }>('get_full_text_content', {
        param: { record_id: props.record.id }
    });

    if (!isSuccess(response)) {
        throw new Error(response.error || '加载完整内容失败');
    }

    return response.data.content;
};

// 通过后端资源主键选择附件，同一条记录中的同名文件也能精确复制。
const handleCopySingleFile = async (resourceId: string) => {
    await clipApi.copySingleFile(props.record.id, resourceId);
    // 错误处理由全局错误处理器自动处理
};

/** 只格式化展示大小；负数表示后端未找到资源或无法读取元数据。 */
const formatFileSize = (bytes: number) => {
    if (bytes === -1) return '未知'; // 文件不存在
    if (bytes === -2) return '未知'; // 无法读取元数据
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
};

// 按常见扩展名选择卡片标签和配色。分类只用于展示。
const fileFormats = [
    { label: '文档', tone: 'document', icon: 'icon-text', extensions: 'pdf doc docx wps odt rtf pages' },
    { label: '表格', tone: 'spreadsheet', icon: 'icon-file', extensions: 'xls xlsx xlsm xlsb et ods csv tsv numbers' },
    { label: '演示文稿', tone: 'document', icon: 'icon-file', extensions: 'ppt pptx dps odp key' },
    { label: '压缩包', tone: 'neutral', icon: 'icon-file', extensions: 'zip rar 7z tar gz bz2 xz tgz' },
    { label: '图片', tone: 'media', icon: 'icon-image', extensions: 'jpg jpeg png gif webp svg bmp ico tiff tif heic heif avif' },
    { label: '音频', tone: 'media', icon: 'icon-file', extensions: 'mp3 wav m4a aac ogg flac opus wma' },
    { label: '视频', tone: 'media', icon: 'video-icon', extensions: 'mp4 mov mkv avi webm m4v wmv flv mpeg mpg 3gp m2ts mts' },
    { label: '文本', tone: 'neutral', icon: 'icon-text', extensions: 'txt md log' },
    { label: '代码或配置', tone: 'neutral', icon: 'icon-text', extensions: 'js ts jsx tsx vue html css py rs java sh ps1 json xml yaml yml toml ini diff patch' },
];
const formatByExtension = new Map(fileFormats.flatMap(format =>
    format.extensions.split(' ').map(extension => [extension, format] as const)
));

type DisplayFile = Pick<FileInfo, 'path'> & Partial<Pick<FileInfo, 'resource_id' | 'size' | 'type'>>;

/** 优先使用后端的资源类型。旧记录只有名称时，仍可展示文件名和后缀。 */
const describeFile = (file: DisplayFile) => {
    if (file.type === 'directory') {
        return { ...file, isFolder: true, label: '文件夹', tone: 'folder', icon: '' };
    }

    const lastDot = file.path.lastIndexOf('.');
    const extension = file.type && file.type !== 'unknown'
        ? file.type.toLowerCase()
        : lastDot > 0 ? file.path.slice(lastDot + 1).toLowerCase() : '';
    const format = formatByExtension.get(extension);
    const label = format?.label ?? '文件';
    return {
        ...file,
        isFolder: false,
        label: extension ? `${label} · ${extension.toUpperCase()}` : label,
        tone: format?.tone ?? 'neutral',
        icon: format?.icon ?? 'icon-file',
    };
};

const fileList = computed(() => {
    if (props.record.type !== 'File') return [];
    if (props.record.file_info?.length) return props.record.file_info.map(describeFile);

    try {
        const names: unknown = JSON.parse(props.record.content);
        return Array.isArray(names)
            ? names.filter((name): name is string => typeof name === 'string').map(path => describeFile({ path }))
            : [];
    } catch {
        return [];
    }
});

const folderCount = computed(() => fileList.value.filter(file => file.isFolder).length);
const folderOnly = computed(() => folderCount.value > 0 && folderCount.value === fileList.value.length);
const videoOnly = computed(() => {
    if (props.record.type !== 'File') return false;
    if (props.record.download_name) return describeFile({ path: props.record.download_name }).icon === 'video-icon';
    return fileList.value.length > 0 && fileList.value.every(file => file.icon === 'video-icon');
});
const fileCountLabel = computed(() => {
    const fileCount = fileList.value.length - folderCount.value;
    const parts: string[] = [];
    if (fileCount) parts.push(`${fileCount} 个文件`);
    if (folderCount.value) parts.push(`${folderCount.value} 个文件夹`);
    return parts.join(' · ');
});

/** 为合法 JSON 增加展示缩进；无法解析时保留原文。 */
const formatJSON = (json: string) => {
    try {
        const parsed = JSON.parse(json);
        return JSON.stringify(parsed, null, 2);
    } catch {
        return json;
    }
};

const getTypeIcon = computed(() => {
    switch (props.record.type) {
        case 'Text':
            return 'icon-text';
        case 'Image':
            return 'icon-image';
        case 'File':
            return 'icon-file';
        case 'JSON':
            return 'icon-json';
        case 'Code':
            return 'icon-code';
        default:
            return 'icon-default';
    }
});

const getTypeTitle = computed(() => {
    switch (props.record.type) {
        case 'Text':
            return '文本';
        case 'Image':
            return '图片';
        case 'File':
            if (folderOnly.value) return '文件夹';
            if (videoOnly.value) return '视频';
            return folderCount.value ? '文件与文件夹' : '文件';
        case 'JSON':
            return 'JSON数据';
        case 'Code':
            return '代码片段';
        default:
            return '其他内容';
    }
});

/** 仅提交记录 ID；保存位置选择与实际磁盘写入由后端完成。 */
const handleSaveAs = async () => {
    await clipApi.imageSaveAs(props.record.id);
};

// 独立看图窗口按记录 ID 加载图片，点击时无需等待卡片缩略图。
const handleImagePreview = async () => {
    await clipApi.openImageViewer(props.record.id);
};

// 处理图片加载错误
const handleImageError = () => {
    console.log('图片加载失败');
    imageProtocolUrl.value = '';
    isImageLoaded.value = false;
    imageError.value = true;
};

/** 清除上次的加载状态，再按当前记录 ID 请求图片路径。 */
const retryLoadImage = async () => {
    if (isLoadingImage.value || props.record.type !== 'Image') {
        return;
    }

    imageProtocolUrl.value = '';
    imageError.value = false;
    isImageLoaded.value = false;
    shouldLoadImage.value = true;
    await loadImage();
};

const syncLabels = {
    pending_upload: '待上传',
    uploading: '上传中',
    uploaded: '已同步',
    pending_download: '待下载',
    downloading: '下载中',
} satisfies Record<CardSyncStatus, string>;

const syncLabel = computed(() => {
    if (import.meta.env.VITE_EDITION === 'local' || !props.syncEnabled) return undefined;
    if (props.syncStatus) return syncLabels[props.syncStatus];
    return props.record.sync_skip_reason;
});

/** 打开确认框并聚焦取消，避免直接确认危险操作。 */
const handleDelete = async () => {
    showConfirm.value = true;
    await nextTick();
    cancelDeleteButton.value?.focus();
};

/** 删除范围由当前版本的后端决定。 */
const confirmDelete = async () => {
    if (deleting.value) return;
    deleting.value = true;
    const record = props.record;
    try {
        const response = await clipApi.deleteRecord(record.id);
        if (isSuccess(response)) {
            showConfirm.value = false;
            emit('delete', record);
        }
    } finally {
        deleting.value = false;
    }
};

const cancelDelete = () => {
    if (!deleting.value) showConfirm.value = false;
};

/** 提交新的置顶状态。全局只保留一条置顶的规则由后端执行。 */
const handlePin = async () => {
    const newPinnedFlag = !props.record.pinned_flag ? 1 : 0;
    const response = await clipApi.setPinned(props.record.id, newPinnedFlag);
    if (isSuccess(response)) emit('pin', props.record);
};

// 图片加载状态与本地资源一致，不依赖远端下载状态。
const getImageLoadingText = computed(() => isLoadingImage.value ? '加载中...' : '点击加载图片');

// 图片懒加载和内存清理观察器
onMounted(() => {
    if (props.record.type === 'Image' && imageContainer.value) {
        intersectionObserver.value = new IntersectionObserver(
            (entries) => {
                const entry = entries[0];

                if (entry.isIntersecting) {
                    clearPendingImageCleanup();
                    // 进入视窗 - 加载图片
                    if (!shouldLoadImage.value) {
                        triggerImageLoad();
                    }
                } else {
                    // 离开视窗 - 清理内存（但保持观察器运行）
                    if (imageProtocolUrl.value) {
                        // 延迟清理，避免快速滚动时频繁加载
                        clearPendingImageCleanup();
                        imageCleanupTimer = setTimeout(() => {
                            imageCleanupTimer = null;
                            // 再次检查卡片是否仍在视口外，避免旧定时器误清理。
                            if (!isImageContainerNearViewport()) {
                                clearImageMemory();
                            }
                        }, 2000); // 2秒延迟清理
                    }
                }
            },
            {
                rootMargin: '200px', // 增加边距，提前加载
                threshold: 0
            }
        );

        intersectionObserver.value.observe(imageContainer.value);
    }
});

// 组件卸载时清理
onUnmounted(() => {
    clearPendingImageCleanup();
    if (intersectionObserver.value) {
        intersectionObserver.value.disconnect();
        intersectionObserver.value = null;
    }
    // 清理图片内存
    clearImageMemory();
});
</script>

<style scoped>
.clip-card {
    background: var(--card-bg);
    border-radius: var(--radius-lg);
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.05);
    margin: 0 var(--spacing-xl) var(--card-margin) var(--spacing-xl);
    transition: all 0.3s cubic-bezier(0.25, 0.8, 0.25, 1);
    cursor: pointer;
    border: var(--border-width) solid var(--border-color, #e2e8f0);
    position: relative;
    overflow: hidden;
}

.clip-card:hover {
    box-shadow: 0 8px 25px rgba(44, 122, 123, 0.15), 0 3px 10px rgba(0, 0, 0, 0.1);
    border-color: rgba(44, 122, 123, 0.3);
    transform: translateY(-4px);
    background: #ffffff;
}

/* 置顶卡片的悬停效果 */
.clip-card.is-pinned:hover {
    box-shadow: 0 8px 25px rgba(44, 122, 123, 0.25), 0 3px 10px rgba(0, 0, 0, 0.15);
    border-color: rgba(44, 122, 123, 0.5);
    background: #fefefe;
}

.clip-card.is-pinned {
    background: var(--pinned-bg, #f8fafc);
    border-left: var(--spacing-xs) solid var(--primary-color);
    box-shadow: 0 4px 12px rgba(44, 122, 123, 0.12);
}

.card-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--spacing-sm);
    padding: var(--spacing-md) var(--spacing-lg);
    border-bottom: var(--border-width) solid var(--border-color);
    background: #f8fafc;
    position: relative;
}

.card-left {
    display: flex;
    align-items: center;
    flex: 1;
    flex-wrap: wrap;
    min-width: 0;
    gap: 2px var(--spacing-lg);
}

.card-type {
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
    color: var(--text-secondary);
    font-size: 13px;
    font-weight: 500;
}

.type-text {
    font-weight: 500;
    white-space: nowrap;
}

.sync-dot {
    flex: 0 0 8px;
    height: 8px;
    border-radius: 50%;
    background: #95a5a6;
}

.sync-dot[data-status="pending_upload"],
.sync-dot[data-status="pending_download"] {
    background: #f39c12;
}

.sync-dot[data-status="uploading"],
.sync-dot[data-status="downloading"] {
    background: #3498db;
}

.sync-dot[data-status="uploaded"] {
    background: #2ecc71;
}

@media (prefers-reduced-motion: no-preference) {
    .sync-dot[data-status="uploading"],
    .sync-dot[data-status="downloading"] {
        animation: sync-dot-pulse 1s ease-in-out infinite alternate;
    }
}

@keyframes sync-dot-pulse {
    from { opacity: 0.5; }
    to { opacity: 1; }
}

.download-name {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    color: var(--text-secondary);
    font-size: 13px;
}

.time-text {
    font-size: 12px;
    color: var(--text-tertiary, #94a3b8);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 100%;
    transition: color 0.2s ease;
    font-weight: 400;
}

.card-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: 0 0 auto;
    flex-wrap: wrap;
    justify-content: flex-end;
    max-width: 55%;
}

.action-btn {
    flex: 0 0 auto;
    width: 28px;
    height: 28px;
    border-radius: 8px;
    border: none;
    background: transparent;
    color: var(--text-secondary, #a0aec0);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: all 0.2s ease;
    padding: 0;
}

.action-btn:hover {
    background: var(--button-hover-bg, #f1f5f9);
    color: var(--text-primary, #1e293b);
    transform: translateY(-1px);
}

.action-btn:active {
    transform: translateY(0);
}

.action-btn.pin-btn.is-pinned {
    color: var(--primary-color, #2c7a7b);
    background: rgba(44, 122, 123, 0.1);
}


.card-content {
    padding: 16px;
    background: var(--card-bg, #ffffff);
    position: relative;
}

/* 文本内容样式 */
.text-content-container {
    position: relative;
}

.text-content {
    overflow: hidden;
    transition:
        max-height 0.4s cubic-bezier(0.4, 0, 0.2, 1),
        border-color 0.3s ease,
        padding 0.3s ease;
    background: var(--card-bg, #ffffff);
    border-radius: 6px;
    position: relative;
    border: 1px solid transparent;
    padding: 0;

    /* 默认高度，3行以内 */
    max-height: none;
}

.text-content.is-expanded {
    max-height: 400px;
    overflow-y: auto;
    border-color: var(--border-color, #e2e8f0);
    padding: 12px;
}

/* 平滑滚动条显示 - 支持Firefox */
.text-content.scroll-visible {
    scrollbar-width: thin;
    scrollbar-color: var(--scrollbar-thumb, #cbd5e1) var(--scrollbar-track, #f1f5f9);
}

.text-content.scroll-visible::-webkit-scrollbar {
    width: 6px;
}

.text-content.scroll-visible::-webkit-scrollbar-track {
    background: var(--scrollbar-track, #f1f5f9);
    border-radius: 3px;
}

.text-content.scroll-visible::-webkit-scrollbar-thumb {
    background: var(--scrollbar-thumb, #cbd5e1);
    border-radius: 3px;
}

.text-content.scroll-visible::-webkit-scrollbar-thumb:hover {
    background: var(--scrollbar-thumb-hover, #94a3b8);
}

/* 遮罩效果 */
.text-content:not(.is-expanded).has-overlay.overlay-full::after {
    content: '';
    position: absolute;
    bottom: 0;
    left: 0;
    right: 0;
    height: 40px;
    background: linear-gradient(to top, var(--card-bg, #ffffff) 60%, transparent);
    transition: opacity 0.3s ease;
}

.text-content:not(.is-expanded).has-overlay.overlay-partial::after {
    content: '';
    position: absolute;
    bottom: 0;
    left: 0;
    right: 0;
    height: 20px;
    background: linear-gradient(to top, var(--card-bg, #ffffff) 30%, transparent);
    opacity: 0.7;
    transition: opacity 0.3s ease;
}

.text-preview {
    font-size: 14px;
    color: var(--text-primary, #2d3748);
    line-height: 1.7;
    white-space: pre-wrap;
    word-break: break-word;
    margin: 0;
    padding: 0;
    transition: all 0.3s ease;
    /* 允许文本选择 */
    -webkit-user-select: text;
    -moz-user-select: text;
    -ms-user-select: text;
    user-select: text;
}

/* 4-5行内容样式 */
.text-content.overlay-partial:not(.is-expanded) {
    max-height: calc(5 * 24px);
    /* 5行高度 */
}

/* 超过5行内容样式 */
.text-content.overlay-full:not(.is-expanded) {
    max-height: calc(3 * 24px);
    /* 3行高度 */
}

/* 展开控制区域 */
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

.expand-btn:hover {
    color: var(--text-primary, #1e293b);
    background: var(--button-hover-bg, #f1f5f9);
    border-color: var(--border-hover-color, #cbd5e1);
    box-shadow: 0 3px 8px rgba(0, 0, 0, 0.08);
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
    transition:
        opacity 0.3s ease,
        transform 0.3s ease;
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

/* 图片内容样式 */
.image-container {
    position: relative;
    width: 100%;
    height: 200px;
    border-radius: 8px;
    overflow: hidden;
    background: var(--image-bg, #f8fafc);
    display: flex;
    align-items: center;
    justify-content: center;
}

.image-preview {
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
    cursor: default;
    transition: transform 0.3s ease;
    border-radius: 4px;
}

.image-preview:hover {
    transform: scale(1.03);
}

.image-placeholder {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    gap: 12px;
    cursor: pointer;
    transition: all 0.2s ease;
    background: var(--image-placeholder-bg, #f8fafc);
}

.image-placeholder:hover {
    background: var(--image-placeholder-hover-bg, #e2e8f0);
}

.placeholder-icon {
    font-size: 48px;
    opacity: 0.6;
    color: var(--text-secondary, #64748b);
    transition: all 0.2s ease;
}

.image-placeholder:hover .placeholder-icon {
    opacity: 0.8;
    transform: scale(1.1);
}

.placeholder-spinner {
    width: 32px;
    height: 32px;
    border: 3px solid rgba(100, 116, 139, 0.1);
    border-top-color: var(--primary-color, #2c7a7b);
    border-radius: 50%;
    animation: spin 1s linear infinite;
}

.loading-text {
    font-size: 12px;
    color: var(--text-secondary, #64748b);
    font-weight: 500;
}

.image-meta {
    font-size: 11px;
    color: var(--text-tertiary, #94a3b8);
    margin-top: 4px;
}

.image-size-warning {
    color: #dd6b20;
    font-weight: 500;
    margin-left: 4px;
}

.image-error {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    gap: 12px;
    background: var(--error-bg, #fed7d7);
    color: var(--error-color, #e53e3e);
    border-radius: 8px;
}

.image-error .iconfont {
    font-size: 32px;
    opacity: 0.6;
}

.error-text {
    font-size: 12px;
    color: var(--error-color, #e53e3e);
}

.retry-btn {
    background: var(--primary-color, #2c7a7b);
    color: white;
    border: none;
    border-radius: 4px;
    padding: 6px 12px;
    font-size: 11px;
    cursor: pointer;
    transition: all 0.2s ease;
}

.retry-btn:hover {
    background: var(--primary-hover-color, #234e52);
    transform: translateY(-1px);
}

/* 云端下载状态样式 - 图片 */
.image-downloading {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    gap: 12px;
    background: linear-gradient(135deg, #e3f2fd 0%, #f0f9ff 100%);
    border-radius: 8px;
    position: relative;
}

.downloading-spinner {
    width: 32px;
    height: 32px;
    border: 3px solid rgba(33, 150, 243, 0.2);
    border-top-color: #2196f3;
    border-radius: 50%;
    animation: download-spin 1.2s linear infinite;
}

@keyframes download-spin {
    0% { transform: rotate(0deg); }
    100% { transform: rotate(360deg); }
}

.downloading-icon {
    font-size: 24px;
    color: #2196f3;
    opacity: 0.8;
    animation: download-pulse 2s ease-in-out infinite;
}

@keyframes download-pulse {
    0%, 100% { 
        opacity: 0.8; 
        transform: scale(1);
    }
    50% { 
        opacity: 1; 
        transform: scale(1.1);
    }
}

.downloading-text {
    font-size: 13px;
    color: #1976d2;
    font-weight: 500;
    text-align: center;
}

/* 云端下载状态样式 - 文件 */
.file-downloading {
    padding: 20px;
    background: linear-gradient(135deg, #e8f5e8 0%, #f0fff4 100%);
    border-radius: 8px;
    border: 1px solid #4caf50;
}

.downloading-container {
    display: flex;
    align-items: center;
    gap: 16px;
}

.file-downloading .downloading-spinner {
    width: 24px;
    height: 24px;
    border: 2px solid rgba(76, 175, 80, 0.3);
    border-top-color: #4caf50;
    flex-shrink: 0;
}

.file-downloading .downloading-icon {
    font-size: 20px;
    color: #4caf50;
    flex-shrink: 0;
}

.downloading-info {
    display: flex;
    flex-direction: column;
    gap: 4px;
    flex: 1;
}

.file-downloading .downloading-text {
    font-size: 14px;
    color: #2e7d32;
    font-weight: 500;
    margin: 0;
}

.downloading-desc {
    font-size: 12px;
    color: #4caf50;
    opacity: 0.8;
}

/* 文件内容样式 */
.file-content {
    background: var(--card-bg, #fff);
    border-radius: 8px;
}

.file-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-height: 180px;
    overflow-y: auto;
    padding: 4px;
    padding-right: 8px;
    scrollbar-width: thin;
    scrollbar-color: var(--scrollbar-thumb, #cbd5e1) var(--scrollbar-track, #f1f5f9);
}

.file-list::-webkit-scrollbar {
    width: 5px;
}

.file-list::-webkit-scrollbar-track {
    background: var(--scrollbar-track, #f1f5f9);
    border-radius: 4px;
}

.file-list::-webkit-scrollbar-thumb {
    background: var(--scrollbar-thumb, #cbd5e1);
    border-radius: 4px;
    transition: background 0.2s ease;
}

.file-list::-webkit-scrollbar-thumb:hover {
    background: var(--scrollbar-thumb-hover, #94a3b8);
}

.file-item {
    --file-accent: #475569;
    --file-tint: rgba(71, 85, 105, 0.09);
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    background: var(--item-bg, #f8fafc);
    border-radius: 8px;
    transition: all 0.2s ease;
    border: 1px solid var(--border-color, #e2e8f0);
}

.file-item:hover {
    background: var(--item-hover-bg, #f1f5f9);
    border-color: var(--border-hover-color, #cbd5e1);
    transform: translateY(-2px);
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.05);
}

.file-icon-wrapper {
    color: var(--file-accent);
    width: 36px;
    height: 36px;
    border-radius: 8px;
    background: var(--file-tint);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    font-size: 18px;
}

.file-icon-wrapper .iconfont {
    font-size: 17px;
}

.folder-icon {
    position: relative;
    display: inline-block;
    box-sizing: border-box;
    flex-shrink: 0;
    width: 1.12em;
    height: 0.75em;
    margin-top: 0.2em;
    border: 1.5px solid currentColor;
    border-radius: 0.15em;
}

.folder-icon::before {
    position: absolute;
    content: '';
    width: 0.42em;
    height: 0.22em;
    left: -1.5px;
    bottom: 100%;
    border: 1.5px solid currentColor;
    border-bottom: 0;
    border-radius: 0.12em 0.12em 0 0;
}

/* 播放窗口和三角形共用文字颜色，卡片标题和附件行可直接复用。 */
.video-icon {
    box-sizing: border-box;
    display: inline-flex;
    flex-shrink: 0;
    align-items: center;
    justify-content: center;
    width: 1.22em;
    height: 0.88em;
    border: 1.5px solid currentColor;
    border-radius: 0.16em;
}

.video-icon::before {
    content: '';
    margin-left: 0.08em;
    border-block: 0.21em solid transparent;
    border-left: 0.34em solid currentColor;
}

.file-item[data-tone="folder"] {
    --file-accent: #8a561c;
    --file-tint: rgba(182, 117, 37, 0.12);
}

.file-item[data-tone="document"] {
    --file-accent: #375e91;
    --file-tint: rgba(70, 112, 168, 0.1);
}

.file-item[data-tone="spreadsheet"] {
    --file-accent: #25664f;
    --file-tint: rgba(43, 126, 92, 0.1);
}

.file-item[data-tone="media"] {
    --file-accent: #66518f;
    --file-tint: rgba(111, 88, 153, 0.1);
}

.file-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
}

.file-name {
    font-size: 13px;
    color: var(--text-primary, #2d3748);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-weight: 500;
}

.file-meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 3px 6px;
    font-size: 12px;
    color: var(--text-secondary, #64748b);
}

.file-format {
    box-sizing: border-box;
    max-width: 100%;
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--file-tint);
    color: var(--file-accent);
    font-weight: 600;
    line-height: 1.4;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
}

.file-status {
    font-size: 10px;
    font-weight: 500;
    padding: 1px 4px;
    border-radius: 3px;
}

.file-missing {
    color: #e53e3e;
    background: rgba(229, 62, 62, 0.1);
}

.file-error {
    color: #d69e2e;
    background: rgba(214, 158, 46, 0.1);
}

.file-count {
    margin-top: 10px;
    font-size: 11px;
    color: var(--text-secondary, #64748b);
    text-align: right;
    padding-right: 6px;
}

.oversized-warning {
    margin-top: 8px;
    padding: 6px 8px;
    background: rgba(221, 107, 32, 0.08);
    border: 1px solid rgba(221, 107, 32, 0.2);
    border-radius: 4px;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: #dd6b20;
}

.oversized-warning .iconfont {
    font-size: 12px;
    flex-shrink: 0;
}

/* 单文件复制按钮样式 */
.single-copy-btn {
    padding: 4px 8px;
    background: var(--primary-color, #2c7a7b);
    color: white;
    border: none;
    border-radius: 4px;
    font-size: 11px;
    cursor: pointer;
    transition: all 0.2s ease;
    flex-shrink: 0;
    opacity: 0.8;
}

.single-copy-btn:hover {
    background: var(--primary-hover, #285e61);
    opacity: 1;
    transform: translateY(-1px);
}

.single-copy-btn:active {
    transform: translateY(0);
}

/* JSON和代码内容样式 */
.json-content,
.code-content,
.default-content {
    display: flex;
    gap: 12px;
    background: var(--item-bg, #f8fafc);
    border-radius: 8px;
    padding: 14px;
    border: 1px solid var(--border-color, #e2e8f0);
    transition: all 0.3s ease;
}

.content-icon {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    background: rgba(44, 122, 123, 0.1);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
}

.content-icon i {
    color: var(--primary-color, #2c7a7b);
}

.json-preview,
.code-preview {
    flex: 1;
    font-size: 13px;
    color: var(--text-primary, #2d3748);
    white-space: pre-wrap;
    word-break: break-word;
    margin: 0;
    line-height: 1.5;
    overflow-x: auto;
    max-height: 180px;
    transition: all 0.3s ease;
    /* 允许文本选择 */
    -webkit-user-select: text;
    -moz-user-select: text;
    -ms-user-select: text;
    user-select: text;
}

.confirm-mask {
    position: fixed;
    left: 0;
    top: 0;
    right: 0;
    bottom: 0;
    background: rgba(0, 0, 0, 0.18);
    z-index: 10000;
    display: flex;
    align-items: center;
    justify-content: center;
}

.confirm-dialog {
    background: #fff;
    border-radius: 12px;
    box-shadow: 0 8px 32px rgba(44, 122, 123, 0.18);
    padding: 28px 32px 20px 32px;
    min-width: 260px;
    max-width: 90vw;
    text-align: center;
    animation: popin 0.18s cubic-bezier(.4, 1.6, .6, 1) both;
}

.delete-dialog {
    box-sizing: border-box;
    width: min(300px, calc(100vw - 32px));
    min-width: 0;
    padding: 22px 20px 18px;
    background: var(--card-bg, #fff);
}

.delete-dialog .confirm-title {
    color: var(--text-primary, #2d3748);
    margin-bottom: 20px;
}

.delete-confirm {
    background: #be3d3d;
    color: #fff;
}

@keyframes popin {
    0% {
        transform: scale(0.8);
        opacity: 0;
    }

    100% {
        transform: scale(1);
        opacity: 1;
    }
}

.confirm-title {
    font-size: 18px;
    font-weight: 600;
    color: #2c7a7b;
    margin-bottom: 12px;
}

.confirm-content {
    font-size: 15px;
    color: #333;
    margin-bottom: 22px;
}

.confirm-actions {
    display: flex;
    justify-content: center;
    gap: 18px;
}

.confirm-btn {
    min-width: 68px;
    padding: 7px 0;
    border-radius: 8px;
    border: none;
    font-size: 15px;
    cursor: pointer;
    transition: background 0.2s;
}

.confirm-cancel {
    background: #f5f7fa;
    color: #2c7a7b;
    border: 1px solid #e2e8f0;
}

.confirm-ok {
    background: var(--primary-color, #2c7a7b);
    color: #fff;
    border: none;
}

.confirm-btn:active {
    opacity: 0.85;
}

/* 自动粘贴警告对话框样式 */
.auto-paste-warning-dialog {
    min-width: 360px;
    max-width: 420px;
    padding: 24px 28px;
    text-align: left;
}

.warning-header {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 16px;
    padding-bottom: 12px;
    border-bottom: 1px solid #ffeaa7;
}

.warning-icon {
    font-size: 24px;
    flex-shrink: 0;
}

.warning-title {
    font-size: 18px;
    font-weight: 600;
    color: #d63031;
    margin: 0;
}

.warning-content {
    margin-bottom: 20px;
}

.warning-description {
    font-size: 15px;
    color: #2d3436;
    margin: 0 0 12px 0;
    font-weight: 500;
}

.warning-list {
    margin: 12px 0 16px 20px;
    padding: 0;
    list-style: none;
}

.warning-list li {
    position: relative;
    font-size: 14px;
    color: #636e72;
    line-height: 1.5;
    margin-bottom: 6px;
    padding-left: 16px;
}

.warning-list li::before {
    content: '•';
    position: absolute;
    left: 0;
    color: #fdcb6e;
    font-weight: bold;
    font-size: 16px;
}

.warning-question {
    font-size: 15px;
    color: #2d3436;
    margin: 16px 0 0 0;
    font-weight: 500;
}

.auto-paste-warning-dialog .confirm-actions {
    margin-top: 20px;
    justify-content: flex-end;
    gap: 12px;
}

.auto-paste-warning-dialog .confirm-btn {
    min-width: 80px;
    padding: 8px 16px;
    font-size: 14px;
}

.auto-paste-warning-dialog .confirm-cancel {
    background: #f8f9fa;
    color: #636e72;
    border: 1px solid #ddd;
}

.auto-paste-warning-dialog .confirm-cancel:hover {
    background: #e9ecef;
    border-color: #adb5bd;
}

.auto-paste-warning-dialog .confirm-ok {
    background: #00b894;
    color: white;
    border: none;
}

.auto-paste-warning-dialog .confirm-ok:hover {
    background: #00a085;
}

/* 响应式设计 - 针对不同窗口尺寸优化 */

/* 中等屏幕 - 平板竖屏 */
@media (max-width: 768px) {
  .card-header {
    padding: 12px 14px;
  }

  .card-actions {
    gap: 8px;
  }

  .action-btn {
    width: 26px;
    height: 26px;
    font-size: 14px;
  }

  /* 图片类型卡片需要显示更多按钮，调整间距 */
  .clip-card[data-type="Image"] .card-actions {
    gap: 6px;
  }

  .clip-card[data-type="Image"] .action-btn {
    width: 24px;
    height: 24px;
    font-size: 13px;
  }
}

/* 小屏幕 - 手机横屏 */
@media (max-width: 480px) {
  .clip-card {
    margin: 0 12px 12px 12px;
    border-radius: 8px;
  }

  /* 移动设备上减弱悬停效果的位移，避免布局跳动 */
  .clip-card:hover {
    transform: translateY(-2px);
  }
  
  .card-header {
    padding: 10px 12px;
  }
  
  .card-left {
    column-gap: 7px;
  }
  
  .card-type .type-text {
    font-size: 12px;
  }
  
  .time-text {
    font-size: 11px;
  }
  
  .card-actions {
    gap: 4px;
  }

  .action-btn {
    width: 20px;
    height: 20px;
    font-size: 12px;
  }

  /* 图片类型卡片在小屏幕上的特殊处理 */
  .clip-card[data-type="Image"] .card-actions {
    gap: 3px; /* 进一步减少间距 */
  }

  .clip-card[data-type="Image"] .action-btn {
    width: 18px;
    height: 18px;
    font-size: 11px;
  }
  
  .card-content {
    padding: 10px 12px 12px 12px;
  }
  
  .image-container {
    height: 160px;
  }
  
  .file-item {
    padding: 8px 10px;
    gap: 8px;
  }
  
  .file-icon-wrapper {
    width: 28px;
    height: 28px;
    font-size: 16px;
  }
  
  .file-name {
    font-size: 12px;
  }
  
  .file-meta {
    font-size: 11px;
  }
  
  .single-copy-btn {
    padding: 3px 6px;
    font-size: 10px;
  }
  
  .json-content,
  .code-content,
  .default-content {
    padding: 10px;
    gap: 8px;
  }
  
  .content-icon {
    width: 24px;
    height: 24px;
  }
  
  .json-preview,
  .code-preview {
    font-size: 12px;
    max-height: 120px;
  }
  
}

@media (max-width: 360px) {
  .clip-card {
    margin: 0 8px 10px 8px;
  }
  
  .card-header {
    padding: 8px 10px;
  }
  
  .card-left {
    column-gap: 6px;
  }
  
  .card-actions {
    gap: 2px;
  }

  .action-btn {
    width: 16px;
    height: 16px;
    font-size: 10px;
    border-radius: 4px; /* 减小圆角适应更小尺寸 */
  }

  /* 图片类型卡片在超小屏幕上的处理 */
  .clip-card[data-type="Image"] .card-actions {
    gap: 1px; /* 最小间距 */
  }

  .clip-card[data-type="Image"] .action-btn {
    width: 15px;
    height: 15px;
    font-size: 9px;
  }
  
  .card-content {
    padding: 8px 10px 10px 10px;
  }
  
  .image-container {
    height: 140px;
  }
  
  .file-list {
    max-height: 120px;
  }
  
  .file-item {
    padding: 6px 8px;
    gap: 6px;
  }
  
  .json-content,
  .code-content,
  .default-content {
    padding: 8px;
    gap: 6px;
  }
  
  .json-preview,
  .code-preview {
    font-size: 12px;
    max-height: 100px;
  }
}

/* 针对Tauri窗口的特殊优化 - 窄窗口模式 */
@media (max-width: 500px) and (min-height: 600px) {
  .clip-card {
    margin: 0 16px 14px 16px;
  }

  .card-header {
    padding: 10px 14px;
  }

  .card-left {
    column-gap: 7px;
  }

  .card-actions {
    gap: 5px;
  }

  .action-btn {
    width: 22px;
    height: 22px;
    font-size: 12px;
  }

  /* 图片类型的特殊处理 */
  .clip-card[data-type="Image"] .card-actions {
    gap: 4px;
  }

  .clip-card[data-type="Image"] .action-btn {
    width: 20px;
    height: 20px;
    font-size: 11px;
  }

  .card-type .type-text {
    font-size: 12px;
  }

  .time-text {
    font-size: 11px;
  }
}

/* Windows和macOS平台差异化处理 */
@supports (-webkit-backdrop-filter: blur()) {
  /* macOS样式优化 */
  .clip-card {
    backdrop-filter: blur(10px);
    background: rgba(255, 255, 255, 0.9);
  }
  
  .clip-card:hover {
    backdrop-filter: blur(15px);
    background: rgba(255, 255, 255, 0.95);
  }
}

/* 暗色模式下的响应式优化 */
@media (prefers-color-scheme: dark) {
  .file-item {
    --item-bg: #3a3a3a;
    --item-hover-bg: #404040;
    --border-color: #4a4a4a;
    --border-hover-color: #5a5a5a;
    --file-accent: #cbd5e1;
    --file-tint: rgba(203, 213, 225, 0.1);
  }

  .file-item[data-tone="folder"] {
    --file-accent: #e7bc83;
  }

  .file-item[data-tone="document"] {
    --file-accent: #abc7ed;
  }

  .file-item[data-tone="spreadsheet"] {
    --file-accent: #9fd2b8;
  }

  .file-item[data-tone="media"] {
    --file-accent: #cbb8e9;
  }

  /* 暗色模式下的悬停效果 */
  .clip-card:hover {
    box-shadow: 0 8px 25px rgba(78, 154, 154, 0.15), 0 3px 10px rgba(0, 0, 0, 0.4);
    border-color: rgba(78, 154, 154, 0.4);
    background: #333333;
  }

  .clip-card.is-pinned:hover {
    box-shadow: 0 8px 25px rgba(78, 154, 154, 0.25), 0 3px 10px rgba(0, 0, 0, 0.5);
    border-color: rgba(78, 154, 154, 0.6);
    background: #383838;
  }

  @media (max-width: 480px) {
    .clip-card {
      --card-bg: #2d2d2d;
      --border-color: #3d3d3d;
    }
    
    .json-content,
    .code-content,
    .default-content {
      --item-bg: #3a3a3a;
      --border-color: #4a4a4a;
    }
  }
  
  @supports (-webkit-backdrop-filter: blur()) {
    .clip-card {
      backdrop-filter: blur(10px);
      background: rgba(45, 45, 45, 0.9);
    }
    
    .clip-card:hover {
      backdrop-filter: blur(15px);
      background: rgba(45, 45, 45, 0.95);
      box-shadow: 0 8px 25px rgba(78, 154, 154, 0.2), 0 3px 10px rgba(0, 0, 0, 0.3);
      border-color: rgba(78, 154, 154, 0.4);
    }

    .clip-card.is-pinned:hover {
      box-shadow: 0 8px 25px rgba(78, 154, 154, 0.3), 0 3px 10px rgba(0, 0, 0, 0.4);
      border-color: rgba(78, 154, 154, 0.6);
      background: rgba(50, 50, 50, 0.98);
    }
  }
}

/* 高DPI屏幕优化 */
@media (-webkit-min-device-pixel-ratio: 2), (min-resolution: 192dpi) {
  .action-btn,
  .single-copy-btn {
    border: 0.5px solid transparent;
  }
  
  .clip-card {
    border-width: 0.5px;
  }
}

@keyframes spin {
  from { transform: rotate(0deg); }
  to { transform: rotate(360deg); }
}

</style>
