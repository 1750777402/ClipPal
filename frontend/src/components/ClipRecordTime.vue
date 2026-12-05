<template>
    <time v-if="absoluteTime" :datetime="absoluteTime.iso" :title="absoluteTime.local">{{ relativeTime }}</time>
</template>

<script lang="ts">
import type { InjectionKey, Ref } from 'vue';

export const recordClockKey: InjectionKey<Readonly<Ref<number>>> = Symbol('recordClock');
</script>

<script setup lang="ts">
import { computed, inject } from 'vue';
import { format, formatDistance } from 'date-fns';
import { zhCN } from 'date-fns/locale';

const props = defineProps<{ timestamp: number }>();
const now = inject(recordClockKey, null);

const absoluteTime = computed(() => {
    const date = new Date(props.timestamp);
    if (!Number.isFinite(date.getTime())) return null;
    return { iso: date.toISOString(), local: format(date, 'yyyy-MM-dd HH:mm:ss') };
});

// 只让时间标签依赖共享时钟，列表和卡片正文无需重新渲染。
const relativeTime = computed(() => {
    if (!absoluteTime.value) return '';
    const currentTime = now?.value ?? Date.now();
    const elapsed = currentTime - props.timestamp;
    // 本机时钟落后于记录时间时，显示本地日期时间，避免历史记录显示为“几分钟后”。
    if (elapsed < -1_000) return absoluteTime.value.local;
    // 新记录可能在两次时钟更新之间到达，先显示“刚刚”。
    if (elapsed < 5_000) return '刚刚';
    return formatDistance(props.timestamp, currentTime, { addSuffix: true, locale: zhCN });
});
</script>
