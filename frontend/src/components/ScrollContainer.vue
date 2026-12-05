<template>
  <div class="clipboard-panel">
    <header class="panel-header">
      <span class="panel-title">Clip Pal</span>
      <input v-model="search" class="search-input" placeholder="搜索剪贴记录..." />
      <div class="header-icons">
        <CommercialAccount v-if="CommercialAccount" @change="smartRefresh" />
        <button class="icon-button iconfont icon-setting settings-button" title="设置" type="button" @click="showSettings = true"></button>
      </div>
    </header>
    <SyncCardPolling v-if="SyncCardPolling" :content-keys="visibleSyncKeys" @change="syncStates = $event" />

    <!-- 只在初始加载和空状态时显示 -->
    <div v-if="isInitialLoading && displayCards.length === 0" class="loading-container">
      <div class="loading-spinner"></div>
      <span class="loading-text">加载中...</span>
    </div>

    <div v-else-if="loadError && displayCards.length === 0" class="empty-state load-error-state">
      <div class="empty-text">剪贴板记录暂时无法加载</div>
      <div class="empty-subtitle">请检查后重试</div>
      <button class="load-retry-btn" type="button" @click="retryLoadRecords">重试</button>
    </div>

    <!-- 刷新和局部更新共用同一个容器，保留滚动位置和卡片状态。 -->
    <div class="clip-list" v-else ref="scrollContainer" @scroll.passive="handleScroll">
      <div v-if="loadError" class="load-error-banner" role="status">
        列表更新失败，当前显示的是已有记录
        <button class="load-retry-btn" type="button" @click="retryLoadRecords">重试</button>
      </div>

      <!-- 空状态显示 -->
      <div v-if="displayCards.length === 0 && !isInitialLoading && !isRefreshing && !loadError" class="empty-state">
        <div class="empty-text">暂无数据</div>
        <div class="empty-subtitle">剪贴板记录为空</div>
      </div>

      <!-- 卡片列表 -->
      <div class="virtual-content" :style="{ height: `${virtualTotalHeight}px` }">
        <div
          v-for="virtualItem in virtualItems"
          :key="virtualItem.item.id"
          class="virtual-item"
          :style="{ transform: `translateY(${virtualItem.offsetY}px)` }">
          <ClipCard
            v-memo="[virtualItem.item.id, virtualItem.item.pinned_flag, virtualItem.item.content, virtualItem.item.content_truncated, virtualItem.item.created, virtualItem.item.file_info, virtualItem.item.sync_skip_reason, virtualItem.item.download_name, virtualItem.item.sync_content_key, responsive.isMobile.value, syncStates.enabled, cardStatus(virtualItem.item)]"
            :record="virtualItem.item"
            :sync-enabled="syncStates.enabled"
            :sync-status="cardStatus(virtualItem.item)"
            :is-mobile="responsive.isMobile.value"
            @click="handleCardClick"
            @pin="handlePin"
            @delete="handleDel" />
        </div>
      </div>

      <!-- 分页加载状态 -->
      <div v-if="isFetchingMore" class="bottom-loading">
        <div class="loading-spinner small"></div>
        <span>加载更多...</span>
      </div>

      <!-- 没有更多数据提示 -->
      <div v-if="!hasMore && cards.length > 0" class="bottom-loading">没有更多了</div>
    </div>

    <SettingsDialog v-if="showSettings" v-model="showSettings" />
    
    <!-- 回到顶部按钮 -->
    <button 
      v-show="showBackToTop" 
      class="back-to-top-btn" 
      @click="scrollToTop"
      title="回到顶部"
      type="button"
    >
      <span class="iconfont icon-huidaodingbu"></span>
    </button>
  </div>
</template>


<script setup lang="ts">
// 主列表负责搜索、分页和虚拟滚动，卡片负责单条记录的展示与操作。
import { listen } from '@tauri-apps/api/event';
import { computed, ref, shallowRef, onMounted, onBeforeUnmount, watch, nextTick, defineAsyncComponent, provide } from 'vue';
import SettingsDialog from './SettingsDialog.vue';
import ClipCard from './ClipCard.vue';
import { recordClockKey } from './ClipRecordTime.vue';
import { useWindowAdaptive } from '../utils/responsive';
import { clipApi, isSuccess } from '../utils/api';
import { createDebouncedFunction } from '../utils/memoryManager';
import { useDynamicVirtualScroll } from '../utils/dynamicVirtualScroll';
import type { CardSyncStatus, ClipRecord, RecordChanges, RecordCursor, SyncCardStates } from '../types/global';

const search = ref('');
const keyword = computed(() => search.value.trim());
const isInitialLoading = ref(false);
const isRefreshing = ref(false);
const isFetchingMore = ref(false);
const loadError = ref(false);
const cards = ref<ClipRecord[]>([]);
const pageSize = 20;
const nextCursor = ref<RecordCursor | null>(null);
const hasMore = computed(() => nextCursor.value !== null);
const pendingChanges = new Map<string, 'upsert' | 'remove'>();
let requestSequence = 0;
let busy = false;
let appliedSearch: string | null = null;
let refreshRequested = false;
let stopped = false;

// 同一个列表共用一个本机时钟。窗口恢复可见时立即重新计算相对时间。
const recordClock = shallowRef(Date.now());
provide(recordClockKey, recordClock);
let clockTimer: number | undefined;

function refreshRecordClock() {
  recordClock.value = Date.now();
}

function updateClockVisibility() {
  window.clearInterval(clockTimer);
  clockTimer = undefined;
  if (document.hidden) return;
  refreshRecordClock();
  clockTimer = window.setInterval(refreshRecordClock, 1_000);
}

// 自建版统一读取可见卡片的状态。下载中的新附件在列表里临时占一张卡片。
const SyncCardPolling = import.meta.env.VITE_EDITION === 'local'
  ? null : defineAsyncComponent(() => import('../extensions/SyncCardPolling.vue'));
const syncStates = shallowRef<SyncCardStates>({ enabled: false, cards: {}, incoming: [] });
const incomingByKey = computed(() => {
  const incoming = new Map<string, SyncCardStates['incoming'][number]>();
  for (const item of syncStates.value.incoming) {
    if (incoming.get(item.content_key)?.status !== 'downloading') incoming.set(item.content_key, item);
  }
  return incoming;
});

function cardStatus(record: ClipRecord): CardSyncStatus | undefined {
  const key = record.sync_content_key;
  if (!key) return undefined;
  return syncStates.value.cards[key] ?? incomingByKey.value.get(key)?.status;
}

const displayCards = computed(() => {
  if (!incomingByKey.value.size) return cards.value;
  const existing = new Set(cards.value.map(card => card.sync_content_key));
  const filter = keyword.value.toLowerCase();
  const incoming: ClipRecord[] = [];
  for (const item of incomingByKey.value.values()) {
    // IPC 数据异常时跳过该临时卡片，不能让一个坏的下载状态中断整个列表渲染。
    if (!item || typeof item.content_key !== 'string' || typeof item.name !== 'string') continue;
    if (existing.has(item.content_key) || !item.name.toLowerCase().includes(filter)) continue;
    incoming.push({
      id: 'download:' + item.content_key,
      type: item.content_key.startsWith('image:') ? 'Image' : 'File',
      content: '',
      created: item.created,
      sync_content_key: item.content_key,
      download_name: item.name,
    });
  }
  return [...incoming.sort((a, b) => b.created - a.created), ...cards.value];
});

const scrollContainer = ref<HTMLElement | null>(null);
const {
  visibleItems: virtualItems,
  totalHeight: virtualTotalHeight,
  heightCache,
  captureScrollAnchor,
} = useDynamicVirtualScroll(displayCards, scrollContainer);

watch(incomingByKey, (current, previous) => {
  for (const key of previous.keys()) {
    if (!current.has(key)) heightCache.delete('download:' + key);
  }
});

const visibleSyncKeys = computed(() => virtualItems.value.flatMap(({ item }) =>
  item.sync_content_key && !item.download_name ? [item.sync_content_key] : []
));

// 回到顶部按钮相关
const showBackToTop = ref(false);

// 使用响应式工具
const responsive = useWindowAdaptive();

// 构建时决定是否引入商业前端，单机产物不包含账号/VIP/支付代码。
const CommercialAccount = import.meta.env.VITE_EDITION === 'commercial'
  ? defineAsyncComponent(() => import('../extensions/CommercialAccount.vue')) : null;

/** 接收卡片点击通知。复制动作已由卡片发起，这里只记录点击。 */
const handleCardClick = async (item: ClipRecord) => {
  // ClipCard组件已经处理了复制逻辑，这里不需要重复调用
  // 可以在这里添加其他需要的逻辑，比如统计、日志等
  console.log('卡片被点击:', item.id);
};

/** 用数据库的降序规则合并卡片。排序值和 ID 可能超过 JS 安全整数。 */
function comparePosition(a: RecordCursor, b: RecordCursor) {
  if (a.pinned !== b.pinned) return b.pinned - a.pinned;
  const order = BigInt(b.sort_order) - BigInt(a.sort_order);
  const difference = order || (BigInt(b.id) - BigInt(a.id));
  return difference > 0n ? 1 : difference < 0n ? -1 : 0;
}

function position(record: ClipRecord): RecordCursor {
  return { pinned: record.pinned_flag ?? 0, sort_order: record.sort_order ?? '0', id: record.id };
}

/** 同一轮列表查询串行执行，搜索变化会立即使之前的响应失效。 */
async function fetchPage(mode: 'reset' | 'refresh' | 'next') {
  if (stopped || busy) return;
  const after = mode === 'next' ? nextCursor.value : null;
  if (mode === 'next' && (!after || appliedSearch !== keyword.value)) return;
  const requestId = requestSequence;
  const requestSearch = keyword.value;
  const size = mode === 'refresh' ? Math.max(pageSize, cards.value.length) : pageSize;

  busy = true;
  isInitialLoading.value = mode !== 'next' && cards.value.length === 0;
  isRefreshing.value = mode !== 'next';
  isFetchingMore.value = mode === 'next';
  loadError.value = false;
  try {
    const response = await clipApi.getClipRecords({ after, size, search: requestSearch });
    if (requestId !== requestSequence || stopped) return;
    if (!isSuccess(response) || !Array.isArray(response.data?.records)) {
      loadError.value = true;
      return;
    }

    const restore = mode === 'refresh' ? captureScrollAnchor() : undefined;
    const byId = new Map(mode === 'next' ? cards.value.map(record => [record.id, record]) : []);
    for (const record of response.data.records) byId.set(record.id, record);
    // 翻页只补入当前窗口的记录。以服务端游标推进，即使这一页需要去重。
    cards.value = [...byId.values()].sort((a, b) => comparePosition(position(a), position(b)));
    appliedSearch = requestSearch;
    nextCursor.value = response.data.next_cursor;
    await nextTick();
    if (requestId !== requestSequence || stopped) return;
    if (mode === 'reset' && scrollContainer.value) scrollContainer.value.scrollTop = 0;
    restore?.();
  } catch (error) {
    if (requestId === requestSequence && !stopped) loadError.value = true;
    if (import.meta.env.DEV) console.error('加载剪贴板列表失败:', error);
  } finally {
    if (requestId === requestSequence && !stopped) {
      busy = false;
      isInitialLoading.value = false;
      isRefreshing.value = false;
      isFetchingMore.value = false;
      processPendingUpdates();
    }
  }
}

/** 增删通知按 ID 合并，Rust 用当前搜索词返回仍存在且命中的卡片。 */
async function applyRecordChanges() {
  const batch = new Map(pendingChanges);
  pendingChanges.clear();
  const upsertedIds = [...batch.keys()].filter(id => batch.get(id) === 'upsert');
  const requestId = requestSequence;
  busy = true;
  try {
    let updated: ClipRecord[] = [];
    if (upsertedIds.length) {
      const response = await clipApi.getChangedClipRecords(upsertedIds, keyword.value);
      if (requestId !== requestSequence || stopped) return;
      if (!isSuccess(response) || !Array.isArray(response.data)) {
        throw new Error(response.error || '无效的记录变更响应');
      }
      updated = response.data;
    }

    const restore = captureScrollAnchor();
    const byId = new Map(cards.value.map(record => [record.id, record]));
    for (const id of batch.keys()) byId.delete(id);
    for (const record of updated) {
      // 只合并到已加载区间。更旧的记录将由游标分页返回。
      if (!nextCursor.value || comparePosition(position(record), nextCursor.value) <= 0) {
        byId.set(record.id, record);
      }
    }
    for (const id of batch.keys()) {
      if (!byId.has(id)) heightCache.delete(id);
    }
    cards.value = [...byId.values()].sort((a, b) => comparePosition(position(a), position(b)));
    await nextTick();
    if (requestId === requestSequence && !stopped) restore?.();
  } catch (error) {
    if (requestId === requestSequence && !stopped) {
      for (const [id, change] of batch) {
        if (!pendingChanges.has(id)) pendingChanges.set(id, change);
      }
      loadError.value = true;
    }
    if (import.meta.env.DEV) console.error('更新剪贴板列表失败:', error);
  } finally {
    if (requestId === requestSequence && !stopped) {
      busy = false;
      processPendingUpdates();
    }
  }
}

function processPendingUpdates() {
  if (stopped || busy || loadError.value || appliedSearch !== keyword.value) return;
  if (refreshRequested) {
    refreshRequested = false;
    void fetchPage('refresh');
  } else if (pendingChanges.size) {
    void applyRecordChanges();
  } else {
    const container = scrollContainer.value;
    if (container && container.scrollHeight <= container.clientHeight && hasMore.value) {
      void fetchPage('next');
    }
  }
}

function queueRecordChanges(change: RecordChanges) {
  for (const id of change.upserted_ids) pendingChanges.set(id, 'upsert');
  for (const id of change.removed_ids) pendingChanges.set(id, 'remove');
  processPendingUpdates();
}

/** 置顶或展示设置变化后重读已加载范围，重新计算分页边界。 */
function smartRefresh() {
  refreshRequested = true;
  processPendingUpdates();
}

function retryLoadRecords() {
  loadError.value = false;
  if (appliedSearch !== keyword.value) {
    void fetchPage('reset');
  } else {
    smartRefresh();
  }
}

/** 更新回顶按钮状态，并在接近底部时提前加载下一页。 */
const handleScroll = () => {
  const container = scrollContainer.value;
  if (!container) return;
  const { scrollTop, clientHeight, scrollHeight } = container;
  showBackToTop.value = scrollTop > Math.max(clientHeight * 0.8, 300);
  if (!loadError.value && scrollTop + clientHeight >= scrollHeight - 200) {
    void fetchPage('next');
  }
};

// 回到顶部功能
const scrollToTop = () => {
  if (!scrollContainer.value) return;

  scrollContainer.value.scrollTo({
    top: 0,
    behavior: 'smooth'
  });
};



// 输入改变时立即使旧请求失效，防抖只控制新查询何时开始。
const searchDebounced = createDebouncedFunction(() => { void fetchPage('reset'); }, 500);
watch(keyword, () => {
  requestSequence++;
  busy = false;
  appliedSearch = null;
  nextCursor.value = null;
  isFetchingMore.value = false;
  loadError.value = false;
  searchDebounced();
}, { flush: 'sync' });

const showSettings = ref(false);
const handlePin = smartRefresh;
const handleDel = (record: ClipRecord) => queueRecordChanges({ upserted_ids: [], removed_ids: [record.id] });

let eventUnlisteners: Array<() => void> = [];

onMounted(async () => {
  document.addEventListener('visibilitychange', updateClockVisibility);
  window.addEventListener('focus', refreshRecordClock);
  updateClockVisibility();

  // 先订阅变更，再读首屏，防止首屏查询期间漏掉已提交记录。
  const listeners = await Promise.allSettled([
    listen<RecordChanges>('clip_record_change', ({ payload }) => queueRecordChanges(payload)),
    listen('clip_record_view_change', smartRefresh),
    listen('open_settings_windows', () => { showSettings.value = true; }),
  ]);
  for (const listener of listeners) {
    if (listener.status === 'fulfilled') {
      if (stopped) listener.value();
      else eventUnlisteners.push(listener.value);
    } else {
      console.error('事件监听失败:', listener.reason);
    }
  }
  if (!stopped && appliedSearch === null && !busy) void fetchPage('reset');
});

onBeforeUnmount(() => {
  stopped = true;
  document.removeEventListener('visibilitychange', updateClockVisibility);
  window.removeEventListener('focus', refreshRecordClock);
  window.clearInterval(clockTimer);
  searchDebounced.cancel();
  eventUnlisteners.forEach(unlisten => unlisten());
  eventUnlisteners = [];
});
</script>


<style scoped>
.clipboard-panel {
  width: 100%;
  height: 100%;
  position: fixed;
  top: 0;
  right: 0;
  background: var(--bg-color, #f5f7fa);
  display: flex;
  flex-direction: column;
  box-shadow: -2px 0 8px rgba(0, 0, 0, 0.05);
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', 'PingFang SC', 'Hiragino Sans GB', 'Microsoft YaHei', 'Roboto', 'Helvetica Neue', Arial, sans-serif;
  transition: background-color 0.3s ease;
}

.panel-header {
  padding: var(--spacing-md) var(--spacing-lg);
  display: flex;
  align-items: center;
  gap: var(--spacing-lg);
  background-color: var(--header-bg);
  border-bottom: var(--border-width) solid var(--header-border, #256d6d);
  color: var(--header-text, #e6fffa);
  font-weight: 600;
  font-size: var(--text-lg);
  user-select: none;
  flex-shrink: 0;
  min-height: var(--header-height);
  height: var(--header-height);
  position: sticky;
  top: 0;
  z-index: 10;
  backdrop-filter: blur(8px);
}

.panel-title {
  display: flex;
  align-items: center;
  gap: var(--spacing-sm);
  white-space: nowrap;
  font-size: calc(var(--text-2xl) * 1.7);
  font-weight: 700;
  letter-spacing: 1.2px;
  flex-shrink: 0;
  min-width: 9rem;
  text-shadow: 0 1px 3px rgba(0, 0, 0, 0.2);
  color: #ffffff;
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', 'SF Pro Display', 'PingFang SC', 'Microsoft YaHei', sans-serif;
}

.search-input {
  flex: 1;
  max-width: none;
  min-width: 12rem;
  padding: var(--spacing-md) var(--spacing-lg);
  border-radius: 25px; /* 改为更大的圆角，实现圆角输入框效果 */
  border: var(--border-width) solid var(--input-border, #88c0d0);
  font-size: calc(var(--text-base) * 1.6);
  background-color: var(--input-bg, #e0f2f1);
  color: var(--input-text, #004d40);
  transition: all 0.3s ease;
  margin: 0 var(--spacing-md);
  height: calc(var(--input-height) * 1.2);
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.1); /* 添加轻微阴影增强圆角效果 */
}

.search-input::placeholder {
  color: #333333cc;
  font-size: inherit;
  font-weight: 500;
}

.search-input:focus {
  outline: none;
  border-color: var(--input-focus-border, #319795);
  box-shadow: 0 0 12px rgba(49, 151, 149, 0.2), 0 2px 8px rgba(0, 0, 0, 0.1); /* 保持原有阴影并添加焦点阴影 */
  background-color: var(--input-focus-bg, #ffffff);
  color: var(--input-focus-text, #222);
  transform: translateY(-1px); /* 轻微上移效果增强交互感 */
}

.loading-container {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: var(--spacing-3xl);
  gap: var(--spacing-lg);
}

.loading-spinner {
  width: 40px;
  height: 40px;
  border: 3px solid var(--spinner-border, #e0f2f1);
  border-top-color: var(--spinner-color, #2c7a7b);
  border-radius: 50%;
  animation: spin 1s linear infinite;
}

.loading-spinner.small {
  width: 24px;
  height: 24px;
  border-width: 2px;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

.loading-text {
  color: var(--text-secondary, #666);
  font-size: 14px;
}

.clip-list {
  overflow-anchor: none;
  flex: 1;
  overflow-y: auto;
  padding: var(--spacing-md) 0;
  scrollbar-width: thin;
  scrollbar-color: var(--scrollbar-thumb) transparent;
  box-sizing: border-box;
  min-height: 0;
  -webkit-overflow-scrolling: touch;
  overscroll-behavior: contain;
  position: relative;
}

.virtual-content {
  position: relative;
  width: 100%;
}

.virtual-item {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
}

.clip-list::-webkit-scrollbar {
  width: 6px;
}

.clip-list::-webkit-scrollbar-thumb {
  background-color: var(--scrollbar-thumb, #81e6d9);
  border-radius: 3px;
}

.clip-list::-webkit-scrollbar-track {
  background: transparent;
}

@keyframes fadeIn {
  from {
    opacity: 0;
  }
  to {
    opacity: 1;
  }
}

.empty-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: var(--spacing-3xl) var(--spacing-xl);
  text-align: center;
  color: var(--text-secondary, #666);
  min-height: 300px;
}

.empty-text {
  font-size: 18px;
  font-weight: 600;
  margin-bottom: var(--spacing-sm);
  color: var(--text-primary, #333);
}

.empty-subtitle {
  font-size: 14px;
  color: var(--text-secondary, #666);
  opacity: 0.8;
}

.load-error-state {
  gap: var(--spacing-sm);
}

.load-error-banner {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: var(--spacing-md);
  padding: var(--spacing-sm) var(--spacing-md);
  color: var(--text-secondary, #666);
  font-size: 13px;
}

.load-retry-btn {
  border: 0;
  border-radius: 6px;
  padding: 6px 12px;
  color: #fff;
  background: var(--primary-color, #2c7a7b);
  cursor: pointer;
}

.load-retry-btn:hover {
  filter: brightness(1.08);
}

.bottom-loading {
  padding: 16px;
  text-align: center;
  font-size: 14px;
  color: var(--text-secondary, #666);
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
}

/* 分批加载样式 */
.batch-loading {
  cursor: pointer;
  transition: all 0.2s ease;
  border-radius: 8px;
  background: var(--batch-bg, #f8fafc);
  border: 1px solid var(--border-color, #e2e8f0);
  margin: 8px 16px;
}

.batch-loading:hover {
  background: var(--batch-hover-bg, #f1f5f9);
  border-color: var(--border-hover-color, #cbd5e1);
}

.batch-info {
  display: flex;
  flex-direction: column;
  gap: 8px;
  align-items: center;
}

.load-more-btn {
  background: var(--primary-color, #2c7a7b);
  color: white;
  border: none;
  border-radius: 6px;
  padding: 6px 16px;
  font-size: 12px;
  cursor: pointer;
  transition: all 0.2s ease;
}

.load-more-btn:hover {
  background: var(--primary-hover-color, #234e52);
  transform: translateY(-1px);
}

.header-icons {
  display: flex;
  gap: var(--spacing-xl);
  align-items: center;
  flex-shrink: 0;
  margin-left: auto;
  padding-left: var(--spacing-lg);
}

.header-icons button.icon-button {
  background: none;
  border: none;
  padding: 4px;
  margin: 0;
  font-size: 20px;
  color: inherit;
  outline: none;
  border-radius: var(--radius-md);
  transition: all 0.2s ease;
}

.icon-button {
  width: 32px;
  height: 32px;
  cursor: pointer;
  transition: all 0.2s ease;
  opacity: 0.9;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-md);
}

.icon-button:hover {
  transform: scale(1.05);
  opacity: 1;
  background-color: rgba(255, 255, 255, 0.12);
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.15);
}

.icon-button.logged-in {
  background-color: rgba(255, 255, 255, 0.15);
  box-shadow: 0 0 0 2px rgba(255, 255, 255, 0.3);
  opacity: 1;
}

.icon-button.logged-in:hover {
  background-color: rgba(255, 255, 255, 0.2);
  box-shadow: 0 0 0 2px rgba(255, 255, 255, 0.4);
}

/* 回到顶部按钮 */
.back-to-top-btn {
  position: fixed;
  bottom: 80px;
  right: 24px;
  width: 48px;
  height: 48px;
  background: linear-gradient(135deg, var(--header-bg, #2c7a7b), #319795);
  color: white;
  border: none;
  border-radius: var(--radius-lg);
  cursor: pointer;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 18px;
  box-shadow: 0 6px 16px rgba(44, 122, 123, 0.25), 0 2px 8px rgba(0, 0, 0, 0.05);
  transition: all 0.3s cubic-bezier(0.4, 0, 0.2, 1);
  z-index: 1000;
  backdrop-filter: blur(12px);
  border: 1px solid rgba(255, 255, 255, 0.15);
}

.back-to-top-btn:hover {
  background: linear-gradient(135deg, #319795, #2dd4bf);
  box-shadow: 0 8px 20px rgba(44, 122, 123, 0.35), 0 3px 12px rgba(0, 0, 0, 0.1);
  transform: translateY(-2px) scale(1.02);
}

.back-to-top-btn:active {
  transform: translateY(0) scale(0.98);
  box-shadow: 0 3px 8px rgba(44, 122, 123, 0.3), 0 1px 4px rgba(0, 0, 0, 0.05);
}

.back-to-top-btn .iconfont {
  font-size: 18px;
  line-height: 1;
}


/* 响应式布局 */
@media (max-width: 768px) {
  .panel-header {
    padding: 12px 16px;
    gap: var(--spacing-md);
  }

  .panel-title {
    font-size: calc(var(--text-xl) * 1.8);
    font-weight: 700;
    letter-spacing: 1px;
    text-shadow: 0 1px 2px rgba(0, 0, 0, 0.18);
    min-width: 7rem;
  }

  .search-input {
    flex: 1;
    max-width: none;
    min-width: 10rem;
    padding: var(--spacing-sm) var(--spacing-md);
    font-size: calc(var(--text-sm) * 1.6);
    margin: 0 var(--spacing-sm);
    height: calc(var(--input-height) * 1.4);
    border-radius: 20px; /* 中等屏幕下稍微小一点的圆角 */
  }

  .header-icons {
    gap: var(--spacing-lg);
    margin-left: auto;
    padding-left: var(--spacing-md);
  }

  .icon-button {
    width: 28px;
    height: 28px;
    font-size: 18px;
  }

  /* 空状态响应式调整 */
  .empty-state {
    padding: var(--spacing-2xl) var(--spacing-md);
    min-height: 250px;
  }

  .empty-text {
    font-size: 16px;
  }

  .empty-subtitle {
    font-size: 13px;
  }

  /* 平板尺寸回到顶部按钮调整 */
  .back-to-top-btn {
    width: 44px;
    height: 44px;
    bottom: 72px;
    right: 20px;
    font-size: 16px;
  }
}

/* 中等尺寸窗口优化 */
@media (max-width: 600px) {
  .panel-header {
    padding: 10px 14px;
    gap: var(--spacing-sm);
  }
  
  .panel-title {
    font-size: calc(var(--text-lg) * 1.8);
    font-weight: 700;
    letter-spacing: 0.8px;
    min-width: 75px;
    text-shadow: 0 1px 2px rgba(0, 0, 0, 0.15);
  }
  
  .search-input {
    flex: 1;
    max-width: none;
    min-width: 8rem;
    padding: var(--spacing-sm) var(--spacing-md);
    font-size: calc(var(--text-sm) * 1.6);
    margin: 0 var(--spacing-xs);
    height: calc(var(--input-height) * 1.2);
    border-radius: 18px; /* 小屏幕下适中的圆角 */
  }
  
  .header-icons {
    gap: var(--spacing-md);
    margin-left: auto;
    padding-left: var(--spacing-sm);
  }
  
  .icon-button {
    width: 26px;
    height: 26px;
    font-size: 16px;
  }
  
  .clip-list {
    padding: 8px 0;
  }

  /* 中等尺寸回到顶部按钮调整 */
  .back-to-top-btn {
    width: 40px;
    height: 40px;
    bottom: 64px;
    right: 18px;
    font-size: 15px;
  }
}

/* 小尺寸窗口优化 */
@media (max-width: 480px) {
  .panel-header {
    padding: 8px 12px;
    gap: var(--spacing-xs);
    min-height: 52px;
  }
  
  .panel-title {
    font-size: calc(var(--text-base) * 1.8);
    font-weight: 700;
    letter-spacing: 0.6px;
    flex-shrink: 0;
    min-width: 75px;
    text-shadow: 0 1px 1px rgba(0, 0, 0, 0.12);
  }
  
  .search-input {
    flex: 1;
    max-width: none;
    min-width: 6rem;
    padding: var(--spacing-xs) var(--spacing-sm);
    font-size: calc(var(--text-xs) * 1.6);
    border-radius: 16px; /* 极小屏幕下保持圆角 */
    margin: 0 calc(var(--spacing-xs) * 0.8);
    height: calc(var(--input-height) * 1.2);
  }
  
  .header-icons {
    gap: var(--spacing-sm);
    margin-left: auto;
    padding-left: var(--spacing-xs);
  }
  
  .icon-button {
    width: 24px;
    height: 24px;
    font-size: 15px;
    opacity: 0.85;
  }
  
  .icon-button:hover {
    opacity: 1;
    transform: scale(1.02);
    background-color: rgba(255, 255, 255, 0.1);
  }
  
  .loading-container {
    padding: 30px 20px;
    gap: 12px;
  }
  
  .loading-spinner {
    width: 32px;
    height: 32px;
    border-width: 2px;
  }
  
  .loading-text {
    font-size: 13px;
  }
  
  .bottom-loading {
    padding: 12px;
    font-size: 13px;
  }

  /* 小屏幕空状态调整 */
  .empty-state {
    padding: var(--spacing-xl) var(--spacing-sm);
    min-height: 200px;
  }

  .empty-text {
    font-size: 15px;
  }

  .empty-subtitle {
    font-size: 12px;
  }

  /* 小屏幕回到顶部按钮调整 */
  .back-to-top-btn {
    width: 38px;
    height: 38px;
    bottom: 60px;
    right: 16px;
    font-size: 14px;
  }
}

/* 极小窗口优化 */
@media (max-width: 360px) {
  .panel-header {
    padding: 6px 10px;
    gap: var(--spacing-xs);
    min-height: 48px;
  }
  
  .panel-title {
    font-size: calc(var(--text-sm) * 1.8);
    font-weight: 700;
    letter-spacing: 0.5px;
    min-width: 70px;
    text-shadow: 0 1px 1px rgba(0, 0, 0, 0.1);
  }
  
  .search-input {
    flex: 1;
    max-width: none;
    min-width: 5rem;
    padding: calc(var(--spacing-xs) * 0.8) var(--spacing-xs);
    font-size: calc(var(--text-xs) * 1.6);
    margin: 0 calc(var(--spacing-xs) * 0.6);
    height: calc(var(--input-height) * 0.95);
    border-radius: 14px; /* 极小窗口下的圆角 */
  }
  
  .header-icons {
    gap: calc(var(--spacing-xs) * 0.8);
    margin-left: auto;
    padding-left: calc(var(--spacing-xs) * 0.8);
  }
  
  .icon-button {
    width: 20px;
    height: 20px;
    font-size: 13px;
  }
  
  /* 极小屏幕空状态调整 */
  .empty-state {
    padding: var(--spacing-lg) var(--spacing-xs);
    min-height: 180px;
  }

  .empty-text {
    font-size: 14px;
    margin-bottom: calc(var(--spacing-xs) * 0.8);
  }

  .empty-subtitle {
    font-size: 11px;
  }

  /* 极小屏幕回到顶部按钮调整 */
  .back-to-top-btn {
    width: 36px;
    height: 36px;
    bottom: 56px;
    right: 14px;
    font-size: 13px;
  }
}

/* Tauri窗口特殊尺寸优化 - 根据窗口设置优化 */
@media (min-width: 400px) and (max-width: 500px) and (min-height: 600px) {
  /* 针对右侧贴边的窄窗口优化 */
  .clipboard-panel {
    font-size: 14px;
  }
  
  .panel-header {
    padding: 12px 16px;
    gap: var(--spacing-md);
  }
  
  .panel-title {
    font-size: calc(var(--text-lg) * 1.8);
    font-weight: 700;
    letter-spacing: 0.8px;
    text-shadow: 0 1px 2px rgba(0, 0, 0, 0.15);
  }
  
  .search-input {
    flex: 1;
    max-width: none;
    min-width: 8rem;
    padding: var(--spacing-sm) var(--spacing-md);
    font-size: calc(var(--text-sm) * 1.1);
    margin: 0 var(--spacing-xs);
    height: calc(var(--input-height) * 1.2);
    border-radius: 18px; /* Tauri窗口特殊尺寸下的圆角 */
  }
  
  .header-icons {
    gap: var(--spacing-md);
    margin-left: auto;
    padding-left: var(--spacing-sm);
  }
  
  .icon-button {
    width: 24px;
    height: 24px;
    font-size: 16px;
  }
}

/* 高度限制时的优化 */
@media (max-height: 500px) {
  .panel-header {
    padding: 8px 12px;
    min-height: 40px;
  }
  
  .panel-title {
    font-size: calc(var(--text-lg) * 1.8);
    font-weight: 600;
    letter-spacing: 0.7px;
    text-shadow: 0 1px 1px rgba(0, 0, 0, 0.1);
  }
  
  .search-input {
    padding: 5px 10px;
    font-size: 12px;
    border-radius: 15px; /* 高度限制时的圆角 */
  }
  
  .clip-list {
    padding: 6px 0;
  }
  
  .loading-container {
    padding: 20px;
    gap: 10px;
  }
  
}

/* Windows平台特殊优化 */
@media (-ms-high-contrast: none), (-ms-high-contrast: active) {
  /* Windows特定样式 */
  .panel-header {
    backdrop-filter: none;
    background-color: var(--header-bg, #2c7a7b);
  }
  
  .search-input {
    border-width: 1px;
  }
}

/* macOS平台特殊优化 */
@supports (-webkit-backdrop-filter: blur()) {
  @media (max-width: 600px) {
    .panel-header {
      backdrop-filter: blur(20px);
      background-color: rgba(44, 122, 123, 0.9);
    }
  }
}

/* 高DPI显示器优化 */
@media (-webkit-min-device-pixel-ratio: 2), (min-resolution: 192dpi) {
  .panel-header {
    border-bottom-width: 0.5px;
  }
  
  .search-input {
    border-width: 0.5px;
  }
  
  .icon-button {
    border: 0.5px solid transparent;
  }
}

/* 暗色模式支持 */
@media (prefers-color-scheme: dark) {
  .clipboard-panel {
    --bg-color: #1a1a1a;
    --border-color: #2d2d2d;
    --header-bg: #1e3a3a;
    --header-border: #2c4a4a;
    --header-text: #e6fffa;
    --input-bg: #2d2d2d;
    --input-border: #3d3d3d;
    --input-text: #e6e6e6;
    --input-focus-bg: #333333;
    --input-focus-border: #4a9a9a;
    --input-focus-text: #ffffff;
    --card-bg: #2d2d2d;
    --text-primary: #e6e6e6;
    --text-secondary: #999999;
    --scrollbar-thumb: #4a9a9a;
    --spinner-border: #333333;
    --spinner-color: #4a9a9a;
  }
  
  .search-input::placeholder {
    color: #b0b0b0dd;
    font-size: inherit;
    font-weight: 500;
  }
  
  /* 暗色模式下的响应式优化 */
  @media (max-width: 480px) {
    .panel-header {
      background-color: rgba(30, 58, 58, 0.95);
    }
    
      .search-input {
    background-color: #3a3a3a;
    border-color: #4a4a4a;
    border-radius: 16px; /* 暗色模式下的圆角 */
  }
  }

  /* 暗色模式下回到顶部按钮 */
  .back-to-top-btn {
    background: linear-gradient(135deg, #1e3a3a, #2c4a4a);
    box-shadow: 0 6px 16px rgba(30, 58, 58, 0.3), 0 2px 8px rgba(0, 0, 0, 0.1);
  }

  .back-to-top-btn:hover {
    background: linear-gradient(135deg, #2c4a4a, #4a7c7c);
    box-shadow: 0 8px 20px rgba(30, 58, 58, 0.4), 0 3px 12px rgba(0, 0, 0, 0.15);
  }

  /* 暗色模式空状态样式 */
  .empty-state {
    color: var(--text-secondary, #999999);
  }

  .empty-text {
    color: var(--text-primary, #e6e6e6);
  }
}
</style>
