<template>
  <div v-if="modelValue" class="settings-overlay" @click.self="handleClose">
    <div class="settings-dialog responsive-dialog" :class="responsiveClasses">
      <div class="settings-header">
        <h2 class="settings-title">设置</h2>
        <button class="close-button" @click="handleClose">×</button>
      </div>

      <div class="settings-content">
        <div class="settings-group">
          <div class="settings-item">
            <div class="settings-label">
              <span>开机自启</span>
              <span class="settings-description">启动系统时自动运行应用</span>
            </div>
            <label class="switch">
              <input type="checkbox" :checked="settings.auto_start === 1" @change="(e: Event) => settings.auto_start = (e.target as HTMLInputElement).checked ? 1 : 0">
              <span class="slider"></span>
            </label>
          </div>

          <div class="settings-item">
            <div class="settings-label">
              <span>最大记录条数</span>
              <span class="settings-description">超过此数量将自动清理旧记录</span>
            </div>
            <div class="number-input">
              <button class="number-button" @click="decreaseMaxRecords">-</button>
              <input type="number" v-model.number="settings.max_records" min="50" :max="recordLimit" autocomplete="off">
              <button class="number-button" @click="increaseMaxRecords">+</button>
            </div>
          </div>

          <div class="settings-item">
            <div class="settings-label">
              <span>窗口快捷键</span>
              <span class="settings-description">按下快捷键显示/隐藏窗口</span>
            </div>
            <div class="shortcut-input" :class="{ 'recording': isRecording, 'error': shortcutError }" @click.stop="startRecording">
              <template v-if="isRecording">
                <span class="recording-text">
                  {{ pressedKeys.length > 0 ? pressedKeys.join('+') : '请按下快捷键组合...' }}
                </span>
              </template>
              <template v-else-if="shortcutError">
                <span class="error-text">{{ shortcutErrorText }}</span>
              </template>
              <template v-else>
                <span>{{ displayShortcut || '点击设置' }}</span>
              </template>
            </div>
          </div>

          <div class="settings-item">
            <div class="settings-label" style="min-width: 0">
              <span>文件备份目录</span>
              <span class="settings-description" style="overflow-wrap: anywhere">
                {{ settings.file_backup_dir || settings.default_file_backup_dir || '应用默认目录' }}
              </span>
            </div>
            <div class="permission-actions">
              <button class="update-button" type="button" @click="pickFileBackupDir">选择目录</button>
              <button v-if="settings.file_backup_dir" class="update-button" type="button"
                @click="settings.file_backup_dir = null">恢复默认</button>
            </div>
          </div>

          <SyncSettingsStatus v-if="SyncSettingsStatus && appCapabilities?.edition === 'self-hosted'"
            :available="appCapabilities.cloud_sync ?? false" v-slot="{ statusText, checked, disabled, setEnabled }">
            <div class="settings-item">
              <div class="settings-label">
                <span>云同步</span>
                <span class="settings-description" aria-live="polite">{{ statusText }}</span>
              </div>
              <label class="switch sync-switch" title="云同步开关立即生效">
                <input type="checkbox" role="switch" aria-label="云同步" :checked="checked"
                  :disabled="disabled" @change="setEnabled">
                <span class="slider"></span>
              </label>
            </div>
          </SyncSettingsStatus>

          <div class="settings-item-wrapper auto-paste-setting">
            <div class="settings-item">
              <div class="settings-label">
                <span>自动粘贴</span>
                <span class="settings-description">双击卡片后自动粘贴到之前获得焦点的窗口</span>
              </div>
              <label class="switch">
                <input type="checkbox" :checked="settings.auto_paste === 1" @change="(e: Event) => settings.auto_paste = (e.target as HTMLInputElement).checked ? 1 : 0">
                <span class="slider"></span>
              </label>
            </div>
            
            <div v-if="autoPastePermission && autoPastePermission !== 'not_required'"
              class="permission-panel" :class="{ 'is-granted': autoPastePermission === 'granted' }">
              <div class="permission-heading" aria-live="polite">
                <span>辅助功能权限</span>
                <span class="permission-status">{{ autoPastePermission === 'granted' ? '已授权' : '未授权' }}</span>
              </div>
              <template v-if="autoPastePermission === 'required'">
                <p class="auto-paste-help">
                  在<strong>系统设置 → 隐私与安全性 → 辅助功能</strong>中启用 ClipPal。返回后会自动检测，若仍未生效，请退出并重新打开 ClipPal。
                </p>
                <div class="permission-actions">
                  <button class="update-button request-permission-button" type="button" :disabled="isRequestingPermission"
                    @click="requestAutoPastePermission">请求授权</button>
                  <button class="update-button" type="button" :disabled="isRequestingPermission"
                    @click="openAccessibilitySettings">打开系统设置</button>
                </div>
              </template>
            </div>

            <div v-if="settings.auto_paste === 1" class="auto-paste-note">
              <i class="iconfont icon-tishi" aria-hidden="true"></i>
              <p class="auto-paste-help">
                自动粘贴使用系统快捷键（macOS 为 ⌘V，Windows 为 Ctrl+V）。如果目标应用改用了其他快捷键，可以关闭自动粘贴。
              </p>
            </div>
          </div>
        </div>
      </div>

      <div class="settings-footer">
        <div class="left-buttons">
          <button class="update-button" @click="checkUpdate">检查更新</button>
        </div>
        <div class="right-buttons">
          <button class="cancel-button" @click="handleClose">取消</button>
          <button class="confirm-button" @click="handleConfirm" :disabled="isSaving || isRecording || isValidatingShortcut || !settingsLoaded || hasErrors">
            {{ isSaving ? '保存中...' : '保存' }}
          </button>
        </div>
      </div>
    </div>
    
  </div>
</template>

<script setup lang="ts">
// 本地设置弹窗管理表单和权限提示，由后端应用快捷键、自启与保留数量。
import { ref, watch, onMounted, onBeforeUnmount, computed, inject, defineAsyncComponent } from 'vue';
import { useWindowAdaptive, generateResponsiveClasses } from '../utils/responsive';
import { settingsApi, isSuccess } from '../utils/api';
import { appCapabilities, loadAppCapabilities } from '../utils/capabilities';
import type { AppSettings, AutoPastePermission } from '../types/global';
import { getCurrentWindow } from '@tauri-apps/api/window';

const props = defineProps<{
  modelValue: boolean
}>();

const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'save', settings: Settings): void
}>();

type Settings = AppSettings;

const pickFileBackupDir = async () => {
  const result = await settingsApi.pickFileBackupDir();
  if (isSuccess(result) && result.data) settings.value.file_backup_dir = result.data;
};

const settings = ref<Settings>({
  auto_start: 0,
  max_records: 200,
  shortcut_key: 'Ctrl+`',
  auto_paste: 1,
  tutorial_completed: 0,
});

const isRecording = ref(false);
const isSaving = ref(false);
const autoPastePermission = ref<AutoPastePermission | null>(null);
const isRequestingPermission = ref(false);
let permissionFocusListener: (() => void) | null = null;
let permissionCheckSequence = 0;

// 重新聚焦仅查询授权状态，不重载表单，也不触发授权弹窗或自动粘贴。
const refreshAutoPastePermission = async () => {
  if (!props.modelValue || isSettingsDialogUnmounted) return;
  const sequence = ++permissionCheckSequence;
  const response = await settingsApi.getAutoPastePermission();
  if (sequence === permissionCheckSequence && props.modelValue && !isSettingsDialogUnmounted && isSuccess(response)) {
    autoPastePermission.value = response.data;
  }
};

/** 用户主动触发系统授权。用请求序号避免迟到的结果覆盖更新的状态。 */
const requestAutoPastePermission = async () => {
  if (isRequestingPermission.value) return;
  isRequestingPermission.value = true;
  const sequence = ++permissionCheckSequence;
  try {
    const response = await settingsApi.requestAutoPastePermission();
    if (sequence === permissionCheckSequence && props.modelValue && isSuccess(response) && !isSettingsDialogUnmounted) {
      autoPastePermission.value = response.data;
      if (response.data === 'required') {
        showMessageBar('请在系统提示或辅助功能设置中允许 ClipPal，授权后返回应用即可重新检测。', 'info');
      }
    }
  } finally { isRequestingPermission.value = false; }
};

/** 打开系统辅助功能设置，返回应用后由焦点监听重新检查授权。 */
const openAccessibilitySettings = async () => {
  if (isRequestingPermission.value) return;
  isRequestingPermission.value = true;
  try { await settingsApi.openAccessibilitySettings(); }
  finally { isRequestingPermission.value = false; }
};
const isValidatingShortcut = ref(false);
const settingsLoaded = ref(false);
const shortcutError = ref('');
const pressedKeys = ref<string[]>([]);

const showMessageBar = inject('showMessageBar') as (message: string, type?: 'info' | 'warning' | 'error') => void;
let isSettingsDialogUnmounted = false;

// 记录上限来自后端版本策略；前端只用于显示和输入范围提示。
const recordLimit = computed(() => appCapabilities.value?.max_records ?? 300);

const SyncSettingsStatus = import.meta.env.VITE_EDITION === 'self-hosted'
  ? defineAsyncComponent(() => import('../extensions/SyncSettingsStatus.vue')) : null;

// 使用响应式工具
const responsive = useWindowAdaptive();
const responsiveClasses = computed(() => generateResponsiveClasses(responsive));

// 使用统一的平台检测
const isMac = computed(() => responsive.isMac.value);
let shortcutValidationToken = 0;

const MODIFIER_KEY_NAMES = ['Control', 'Shift', 'Alt', 'Meta'];
const REGULAR_SHORTCUT_KEYS = ['Ctrl', 'Shift', 'Alt', 'Meta', 'Cmd'];
const KEY_CODE_MAP: Record<string, string> = {
  Backquote: '`',
  Minus: '-',
  Equal: '=',
  BracketLeft: '[',
  BracketRight: ']',
  Backslash: '\\',
  Semicolon: ';',
  Quote: "'",
  Comma: ',',
  Period: '.',
  Slash: '/',
  Space: 'Space',
  Escape: 'Escape',
  Enter: 'Enter',
  Tab: 'Tab',
  Backspace: 'Backspace',
  Delete: 'Delete',
  Insert: 'Insert',
  Home: 'Home',
  End: 'End',
  PageUp: 'PageUp',
  PageDown: 'PageDown',
  ArrowUp: 'ArrowUp',
  ArrowDown: 'ArrowDown',
  ArrowLeft: 'ArrowLeft',
  ArrowRight: 'ArrowRight',
  F1: 'F1',
  F2: 'F2',
  F3: 'F3',
  F4: 'F4',
  F5: 'F5',
  F6: 'F6',
  F7: 'F7',
  F8: 'F8',
  F9: 'F9',
  F10: 'F10',
  F11: 'F11',
  F12: 'F12'
};

// 计算是否有错误
const hasErrors = computed(() => {
  return shortcutError.value !== '' || 
         settings.value.max_records < 50 || 
         settings.value.max_records > recordLimit.value;
});

// 快捷键显示适配
const displayShortcut = computed(() => {
  if (!settings.value.shortcut_key) return '';
  
  let displayKey = settings.value.shortcut_key;
  if (isMac.value) {
    // Mac上显示适配：Meta -> Cmd（因为Meta对应Mac的Cmd键）
    displayKey = displayKey.replace(/\bMeta\b/g, 'Cmd');
  }
  return displayKey;
});

// 简化的错误提示文本
const shortcutErrorText = computed(() => {
  if (!shortcutError.value) return '';
  
  // 根据输入框宽度动态调整文本
  // 如果是较短的错误信息，使用简化版本
  if (
    shortcutError.value.includes('不可用') ||
    shortcutError.value.includes('验证失败') ||
    shortcutError.value.includes('不支持') ||
    shortcutError.value.includes('格式错误')
  ) {
    return '不可用';
  }
  return '快捷键不可用';
});

// 将显示格式转换为存储格式
const convertDisplayToStorage = (displayKey: string): string => {
  if (!isMac.value) return displayKey;
  
  // Mac上存储适配：Cmd -> Meta（因为Mac的Cmd键对应后端的Meta）
  return displayKey.replace(/\bCmd\b/g, 'Meta');
};

/** 按固定顺序收集仍按下的修饰键，用于组成快捷键。 */
const getModifierKeys = (e: KeyboardEvent): string[] => {
  const modifiers: string[] = [];
  if (e.ctrlKey) modifiers.push('Ctrl');
  if (e.shiftKey) modifiers.push('Shift');
  if (e.altKey) modifiers.push('Alt');
  if (e.metaKey) modifiers.push(isMac.value ? 'Cmd' : 'Meta');
  return modifiers;
};

/** 将按键事件转成后端支持的键名，修饰键由单独逻辑处理。 */
const normalizeKeyFromEvent = (e: KeyboardEvent): string | null => {
  if (MODIFIER_KEY_NAMES.includes(e.key)) {
    return null;
  }

  if (e.code.startsWith('Key') && e.code.length === 4) {
    return e.code.slice(3).toUpperCase();
  }

  if (e.code.startsWith('Digit') && e.code.length === 6) {
    return e.code.slice(5);
  }

  return KEY_CODE_MAP[e.code] || null;
};

// 加载设置的统一函数
const loadSettings = async () => {
  settingsLoaded.value = false;
  try {
    const capabilities = await loadAppCapabilities(true);
    if (!capabilities) return;
    const response = await settingsApi.loadSettings();
    if (!isSuccess(response)) {
      showMessageBar(response.error || '系统异常，请稍后重试', 'error');
      return;
    }
    const currentSettings = response.data;
    console.log('当前设置:', currentSettings);
    settings.value = { ...currentSettings };
    autoPastePermission.value = currentSettings.auto_paste_permission ?? null;
    settingsLoaded.value = true;
    // 清除错误状态
    shortcutError.value = '';
    stopRecording();
    if (currentSettings.shortcut_registered === false) {
      showMessageBar('当前快捷键未注册成功，请重新选择快捷键或点击保存重试。', 'warning');
    }
    await refreshAutoPastePermission();
  } catch (error) {
    console.error('加载设置失败:', error);
    showMessageBar('系统异常，请稍后重试', 'error');
  }
};



// 监听弹窗打开时加载设置
watch(() => props.modelValue, async (newVal) => {
  if (newVal) {
    await loadSettings();
  }
}, { immediate: true });



/** 关闭表单，同时让尚未返回的权限结果失效并结束快捷键录制。 */
const handleClose = () => {
  permissionCheckSequence += 1;
  stopRecording();
  emit('update:modelValue', false);
};

/** 表单和快捷键状态通过检查后请求保存，后端确认成功才关闭。 */
const handleConfirm = async () => {
  if (isSaving.value || isRecording.value || isValidatingShortcut.value || !settingsLoaded.value || hasErrors.value) {
    return;
  }
  
  isSaving.value = true;
  try {
    const response = await settingsApi.saveSettings(settings.value);
    if (!isSuccess(response)) {
      // 使用顶部消息栏显示具体的错误信息
      const errorMsg = response.error || '设置保存失败';
      showMessageBar(errorMsg, 'error');
      return;
    }
    emit('save', settings.value);
    handleClose();
  } catch (error) {
    console.error('保存设置失败:', error);
    showMessageBar('系统异常，请稍后重试', 'error');
  } finally {
    isSaving.value = false;
  }
};

/** 每次减少 50 条，达到 50 条后停止减少。 */
const decreaseMaxRecords = () => {
  if (settings.value.max_records > 50) {
    settings.value.max_records -= 50;
  }
};

/** 每次增加最多 50 条，最终值受当前版本上限约束。 */
const increaseMaxRecords = () => {
  if (settings.value.max_records < recordLimit.value) {
    settings.value.max_records = Math.min(settings.value.max_records + 50, recordLimit.value);
  }
};

// 开始录制时清空数组，确保每次独立记录
const startRecording = (_e: any) => {
  if (isSaving.value) return;
  isRecording.value = true;
  pressedKeys.value = [];
  shortcutError.value = '';
  shortcutValidationToken += 1;
};

// 停止录制时清空数组，避免残留
const stopRecording = () => {
  isRecording.value = false;
  pressedKeys.value = [];
  shortcutValidationToken += 1;
  isValidatingShortcut.value = false;
};

// 验证快捷键
const validateShortcut = async (shortcut: string, token: number) => {
  isValidatingShortcut.value = true;
  try {
    // 验证时需要转换为存储格式
    const storageFormat = convertDisplayToStorage(shortcut);
    const response = await settingsApi.validateShortcut(storageFormat);
    const isValid = isSuccess(response) && response.data;
    if (token !== shortcutValidationToken) {
      return false;
    }
    if (!isValid) {
      shortcutError.value = response.error || '快捷键不可用或已被占用';
    } else {
      shortcutError.value = '';
    }
    return isValid;
  } catch (error) {
    if (token === shortcutValidationToken) {
      shortcutError.value = '快捷键验证失败';
    }
    return false;
  } finally {
    if (token === shortcutValidationToken) isValidatingShortcut.value = false;
  }
};



// 精准记录所有按下的键（含修饰键+普通键+特殊键）
const handleKeyDown = async (e: KeyboardEvent) => {
  if (!isRecording.value) return;
  if (e.repeat) return;
  e.preventDefault();

  const modifiers = getModifierKeys(e);
  const normalizedKey = normalizeKeyFromEvent(e);
  const isModifierKey = MODIFIER_KEY_NAMES.includes(e.key);

  if (!isModifierKey && !normalizedKey) {
    shortcutError.value = '当前不支持该按键，请使用字母、数字、符号键或功能键';
    pressedKeys.value = [...modifiers];
    return;
  }

  if (!isModifierKey && e.key === 'Escape' && modifiers.length === 0) {
    stopRecording();
    return;
  }

  // 更新pressedKeys数组 - 始终显示当前状态
  pressedKeys.value = [...modifiers];
  if (normalizedKey) {
    pressedKeys.value.push(normalizedKey);
  }

  // 4. 限制最大按键数（最多4个，避免无意义组合）
  if (pressedKeys.value.length > 4) {
    pressedKeys.value = pressedKeys.value.slice(-4); // 保留最后4个
  }

  // 5. 保存条件：至少1个修饰键 + 1个普通键
  const hasModifier = modifiers.length > 0;
  const hasRegularKey = !!normalizedKey && !REGULAR_SHORTCUT_KEYS.includes(normalizedKey);
  
  if (hasModifier && hasRegularKey) {
    const newShortcut = pressedKeys.value.join('+'); // 按顺序拼接
    
    // 当前设置也要核对系统可用性，避免启动注册失败后跳过检查。
    
    // 实时验证快捷键
    const validationToken = ++shortcutValidationToken;
    const isValid = await validateShortcut(newShortcut, validationToken);
    if (isValid) {
      // 保存时转换为存储格式
      settings.value.shortcut_key = convertDisplayToStorage(newShortcut);
      stopRecording(); // 录制完成
    }
  }
};

// 键释放时精准移除（含修饰键状态检查）
const handleKeyUp = (e: KeyboardEvent) => {
  if (!isRecording.value) return;

  const currentModifiers = getModifierKeys(e);
  const releasedKey = normalizeKeyFromEvent(e);
  const isModifierKey = MODIFIER_KEY_NAMES.includes(e.key);

  if (!isModifierKey && releasedKey) {
    pressedKeys.value = pressedKeys.value.filter(k => k !== releasedKey);
  }

  pressedKeys.value = pressedKeys.value.filter(k => !REGULAR_SHORTCUT_KEYS.includes(k));
  pressedKeys.value = [...currentModifiers, ...pressedKeys.value];
};

// 点击外部时停止录制（原有逻辑保留）
const handleClickOutside = (e: MouseEvent) => {
  if (isRecording.value) {
    const target = e.target as HTMLElement;
    if (!target.closest('.shortcut-input')) {
      stopRecording();
    }
  }
};

/** 将手动检查请求交给根组件统一打开更新弹窗。 */
const checkUpdate = async () => {
  // 发送事件给父组件打开更新对话框
  const event = new CustomEvent('check-update', { detail: {} });
  window.dispatchEvent(event);
};

onMounted(async () => {
  window.addEventListener('keydown', handleKeyDown);
  window.addEventListener('keyup', handleKeyUp);
  window.addEventListener('click', handleClickOutside);

  try {
    const unlistenFocus = await getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (focused) void refreshAutoPastePermission();
    });
    if (isSettingsDialogUnmounted) unlistenFocus();
    else permissionFocusListener = unlistenFocus;
  } catch (error) { console.error('监听辅助功能权限刷新失败:', error); }


});

onBeforeUnmount(() => {
  isSettingsDialogUnmounted = true;
  permissionCheckSequence += 1;
  permissionFocusListener?.();
  stopRecording();
  window.removeEventListener('keydown', handleKeyDown);
  window.removeEventListener('keyup', handleKeyUp);
  window.removeEventListener('click', handleClickOutside);
  

});
</script>

<style scoped>
.permission-actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--spacing-sm);
  margin-top: var(--spacing-sm);
}

.settings-overlay {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background: rgba(0, 0, 0, 0.5);
  display: flex;
  justify-content: center;
  align-items: center;
  z-index: 1000;
  backdrop-filter: blur(4px);
  padding: var(--spacing-xl);
  box-sizing: border-box;
  overflow: hidden;
}

.settings-dialog {
  background: var(--card-bg);
  border-radius: var(--radius-xl);
  box-shadow: var(--shadow-xl);
  display: flex;
  flex-direction: column;
  animation: dialog-in 0.3s cubic-bezier(0.4, 0, 0.2, 1);
  overflow: hidden;
  margin: 0 auto;
  /* 设置弹窗专用的字体放大 */
  --settings-font-scale: 1.25; /* 适度放大25% */
  
  /* 优化字体渲染 */
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', 'PingFang SC', 'Hiragino Sans GB', 'Microsoft YaHei', 'Helvetica Neue', Helvetica, Arial, sans-serif;
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
  text-rendering: optimizeLegibility;
  font-variant-ligatures: normal;
  
  /* 优化文字颜色对比度 */
  --settings-text-primary: #1a1a1a;
  --settings-text-secondary: #666666;
}

/* 响应式弹窗已在responsive.css中定义，这里扩展设置弹窗特定样式 */

@keyframes dialog-in {
  from {
    opacity: 0;
    transform: scale(0.95);
  }

  to {
    opacity: 1;
    transform: scale(1);
  }
}

.settings-header {
  padding: var(--spacing-lg) var(--spacing-xl);
  border-bottom: var(--border-width) solid var(--border-color);
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.settings-title {
  margin: 0;
  font-size: calc(var(--text-xl) * var(--settings-font-scale) * 1.2);
  color: var(--settings-text-primary);
  font-weight: 700;
  letter-spacing: 0.5px;
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.05);
  font-feature-settings: 'kern' 1;
}

.close-button {
  background: none;
  border: none;
  font-size: calc(24px * var(--settings-font-scale));
  color: var(--text-secondary, #666);
  cursor: pointer;
  padding: calc(4px + (var(--settings-font-scale) - 1) * 1px);
  line-height: 1;
  border-radius: calc(4px + (var(--settings-font-scale) - 1) * 1px);
  transition: all 0.2s ease;
}

.close-button:hover {
  background: var(--hover-bg, rgba(0, 0, 0, 0.05));
  color: var(--text-primary, #2d3748);
}

.settings-content {
  padding: var(--spacing-xl) var(--spacing-2xl);
  overflow-y: auto;
  overflow-x: hidden;
  flex: 1;
  min-height: 0;
  max-height: calc(90vh - 7.5rem);
}

.settings-group {
  display: flex;
  flex-direction: column;
  gap: var(--spacing-lg);
}

.settings-item-wrapper {
  display: flex;
  flex-direction: column;
}

.settings-item {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: var(--spacing-xl);
}

.settings-label {
  display: flex;
  flex-direction: column;
  gap: var(--spacing-xs);
  flex: 1;
  min-width: 0;
  overflow: hidden;
}

.settings-label span:first-child {
  font-weight: 600;
  color: var(--settings-text-primary);
  font-size: calc(var(--text-lg) * var(--settings-font-scale) * 1.1);
  letter-spacing: 0.3px;
  text-shadow: 0 0.5px 1px rgba(0, 0, 0, 0.04);
  font-feature-settings: 'kern' 1;
}

.settings-description {
  font-size: calc(var(--text-sm) * var(--settings-font-scale) * 1);
  color: var(--settings-text-secondary);
  line-height: 1.4;
  font-weight: 400;
  opacity: 0.9;
  font-feature-settings: 'kern' 1;
}

/* 开关样式 */
.switch {
  position: relative;
  display: inline-block;
  width: calc(44px + (var(--settings-font-scale) - 1) * 8px);
  height: calc(24px + (var(--settings-font-scale) - 1) * 4px);
}

.switch input {
  opacity: 0;
  width: 0;
  height: 0;
}

.sync-switch {
  flex-shrink: 0;
}

.sync-switch input:disabled + .slider {
  cursor: default;
  opacity: 0.6;
}

.sync-switch input:focus-visible + .slider {
  outline: 2px solid var(--primary-color, #2c7a7b);
  outline-offset: 2px;
}

.slider {
  position: absolute;
  cursor: pointer;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background-color: var(--switch-bg, #ccc);
  transition: .3s;
  border-radius: 24px;
}

.slider:before {
  position: absolute;
  content: "";
  height: calc(20px + (var(--settings-font-scale) - 1) * 3px);
  width: calc(20px + (var(--settings-font-scale) - 1) * 3px);
  left: calc(2px + (var(--settings-font-scale) - 1) * 1px);
  bottom: calc(2px + (var(--settings-font-scale) - 1) * 0.5px);
  background-color: white;
  transition: .3s;
  border-radius: 50%;
}

input:checked+.slider {
  background-color: var(--primary-color, #2c7a7b);
}

input:checked+.slider:before {
  transform: translateX(calc(20px + (var(--settings-font-scale) - 1) * 4px));
}

/* 数字输入框样式 */
.number-input {
  display: flex;
  align-items: center;
  gap: calc(8px + (var(--settings-font-scale) - 1) * 2px);
}

.number-button {
  width: calc(28px + (var(--settings-font-scale) - 1) * 6px);
  height: calc(28px + (var(--settings-font-scale) - 1) * 6px);
  border: 1px solid var(--border-color, #d1d9e6);
  background: var(--button-bg, #fff);
  border-radius: 6px;
  font-size: calc(var(--text-lg) * var(--settings-font-scale) * 0.85);
  color: var(--text-primary, #2d3748);
  cursor: pointer;
  display: flex;
  align-items: center;
  justify-content: center;
  transition: all 0.2s ease;
  font-weight: 600;
  text-shadow: 0 0.5px 1px rgba(0, 0, 0, 0.1);
  font-feature-settings: 'kern' 1;
}

.number-button:hover {
  background: var(--hover-bg, rgba(0, 0, 0, 0.05));
}

.number-input input {
  width: calc(60px + (var(--settings-font-scale) - 1) * 10px);
  height: calc(28px + (var(--settings-font-scale) - 1) * 6px);
  border: 1px solid var(--border-color, #d1d9e6);
  border-radius: 6px;
  text-align: center;
  font-size: calc(var(--text-base) * var(--settings-font-scale) * 0.9);
  color: var(--text-primary, #2d3748);
  background: var(--input-bg, #fff);
  font-weight: 500;
  font-feature-settings: 'kern' 1, 'tnum' 1;
}

/* 快捷键输入框样式 */
.shortcut-input {
  min-width: calc(120px + (var(--settings-font-scale) - 1) * 20px);
  height: calc(32px + (var(--settings-font-scale) - 1) * 6px);
  border: 1px solid var(--border-color, #d1d9e6);
  border-radius: 6px;
  padding: 0 calc(12px + (var(--settings-font-scale) - 1) * 3px);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: calc(var(--text-base) * var(--settings-font-scale) * 0.9);
  color: var(--text-primary, #2d3748);
  background: var(--input-bg, #fff);
  cursor: pointer;
  transition: all 0.2s ease;
  user-select: none;
  position: relative;
  font-weight: 500;
  font-feature-settings: 'kern' 1;
  font-family: 'SF Mono', Monaco, 'Cascadia Code', 'Roboto Mono', Consolas, 'Courier New', monospace;
}

.shortcut-input:hover {
  border-color: var(--primary-color, #2c7a7b);
}

.shortcut-input.recording {
  border-color: var(--primary-color, #2c7a7b);
  background: var(--input-focus-bg, #f0f9f9);
  box-shadow: 0 0 0 2px rgba(44, 122, 123, 0.1);
}

.shortcut-input.error {
  border-color: var(--error-color, #e53e3e);
  background: var(--error-bg, #fff5f5);
}

.shortcut-input.error .error-text {
  color: var(--error-color, #e53e3e);
  font-weight: 600;
  animation: fadeIn 0.2s ease;
}

.recording-text {
  color: var(--primary-color, #2c7a7b);
  animation: pulse 1.5s infinite;
}

@keyframes fadeIn {
  from {
    opacity: 0;
  }
  to {
    opacity: 1;
  }
}

@keyframes pulse {
  0% {
    opacity: 1;
  }

  50% {
    opacity: 0.5;
  }

  100% {
    opacity: 1;
  }
}

.settings-footer {
  display: flex;
  justify-content: space-between; /* 左右分布 */
  align-items: center;
  padding: var(--spacing-md) var(--spacing-lg);
  border-top: 1px solid var(--border-color, #d1d9e6);
  flex-wrap: wrap; /* 小屏自动换行 */
  gap: var(--spacing-md);
  background: var(--footer-bg, #f9fafc);
}

/* 左右按钮组 */
.left-buttons,
.right-buttons {
  display: flex;
  align-items: center;
  gap: var(--spacing-md);
}


/* 右侧按钮样式一致 */
.cancel-button,
.confirm-button {
  border-radius: var(--radius-md);
  padding: var(--spacing-sm) var(--spacing-xl);
  font-size: calc(var(--text-base) * var(--settings-font-scale));
  font-weight: 600;
  cursor: pointer;
  transition: all 0.2s ease;
}

.cancel-button {
  background: var(--button-bg, #fff);
  border: 1px solid var(--border-color, #d1d9e6);
  color: var(--text-primary, #2d3748);
}

.confirm-button {
  background: var(--primary-color, #2c7a7b);
  border: none;
  color: white;
}

.confirm-button:disabled {
  background: var(--disabled-bg, #a0aec0);
  cursor: not-allowed;
}

.cancel-button:hover:not(:disabled) {
  background: var(--hover-bg, rgba(0, 0, 0, 0.05));
}

.confirm-button:hover:not(:disabled) {
  background: var(--primary-hover, #256d6d);
}

/* 权限状态和授权操作放在同一个面板里，已授权时只展示一行状态。 */
.permission-panel {
  margin-top: var(--spacing-md);
  padding: var(--spacing-md) var(--spacing-lg);
  background: var(--permission-bg, #eef4f4);
  border: 1px solid var(--permission-border, #d6e4e4);
  border-radius: var(--radius-lg);
}

.permission-panel.is-granted {
  padding: 0;
  background: transparent;
  border: 0;
}

.permission-heading {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--spacing-xs) var(--spacing-sm);
  color: var(--permission-heading, #24393c);
  font-size: calc(var(--text-sm) * var(--settings-font-scale));
  font-weight: 600;
}

.permission-status {
  padding: 1px 7px;
  border-radius: 999px;
  color: var(--permission-pending-text, #784912);
  background: var(--permission-pending-bg, #f1e7d9);
  font-size: calc(var(--text-xs) * var(--settings-font-scale));
  line-height: 1.5;
}

.is-granted .permission-status,
.permission-panel .request-permission-button {
  color: var(--permission-accent-text, #235d5e);
  background: var(--permission-accent-bg, #dcecea);
}

.auto-paste-help {
  margin: 0;
  color: var(--permission-help, #4d5e65);
  font-size: calc(var(--text-sm) * var(--settings-font-scale));
  line-height: 1.55;
  overflow-wrap: anywhere;
}

.permission-panel .auto-paste-help {
  margin-top: var(--spacing-sm);
}

.permission-panel .auto-paste-help strong {
  font-weight: 600;
  color: var(--permission-heading, #24393c);
}

.permission-panel .permission-actions {
  margin-top: var(--spacing-md);
}

.permission-panel .update-button {
  padding: var(--spacing-xs) var(--spacing-md);
  font-size: calc(var(--text-sm) * var(--settings-font-scale));
  border-color: var(--permission-border, #d6e4e4);
}

.permission-panel .request-permission-button:hover:not(:disabled) {
  background: var(--permission-accent-hover, #cee3e1);
}

.permission-panel .update-button:disabled {
  opacity: 0.55;
  cursor: default;
}

/* 快捷键说明作为自动粘贴设置的补充说明。 */
.auto-paste-note {
  display: flex;
  align-items: flex-start;
  gap: var(--spacing-sm);
  margin-top: var(--spacing-md);
}

.auto-paste-note .iconfont {
  flex-shrink: 0;
  color: var(--permission-note-icon, #657780);
  font-size: calc(var(--text-sm) * var(--settings-font-scale));
  line-height: 1.55;
}

/* 设置弹窗特定的响应式优化 */
/* 基础响应式已在 responsive.css 中处理，这里只做设置弹窗特殊调整 */

/* 不同屏幕尺寸下的字体放大系数调整 */
.bp-xs.settings-dialog {
  --settings-font-scale: 1.35; /* 极小屏幕字体放大35% */
}

.bp-sm.settings-dialog {
  --settings-font-scale: 1.3; /* 小屏幕字体放大30% */
}

.bp-md.settings-dialog {
  --settings-font-scale: 1.25; /* 中等屏幕字体放大25% */
}

/* 极小窗口下的布局调整 */
.bp-xs .settings-item {
  flex-direction: column;
  align-items: flex-start;
  gap: var(--spacing-sm);
}

.bp-xs .settings-label {
  width: 100%;
}

.bp-xs .switch,
.bp-xs .number-input,
.bp-xs .shortcut-input {
  align-self: flex-end;
}

/* 小窗口下的间距优化 */
.bp-sm .settings-content {
  padding: var(--spacing-lg) var(--spacing-xl);
}

.bp-sm .settings-group {
  gap: var(--spacing-md);
}

.update-button {
  background: var(--button-bg, #fff);
  border: 1px solid var(--border-color, #d1d9e6);
  color: var(--text-primary, #2d3748);
  border-radius: var(--radius-md);
  padding: var(--spacing-sm) var(--spacing-xl);
  font-size: calc(var(--text-base) * var(--settings-font-scale));
  font-weight: 600;
  cursor: pointer;
  transition: all 0.2s ease;
}

.update-button:hover {
  background: var(--hover-bg, rgba(0, 0, 0, 0.05));
}

/* Windows平台特殊优化 */
@media (-ms-high-contrast: none), (-ms-high-contrast: active) {
  .settings-overlay {
    backdrop-filter: none;
    background: rgba(0, 0, 0, 0.6);
  }
  
  .settings-dialog {
    box-shadow: 0 8px 32px rgba(0, 0, 0, 0.3);
  }
}

/* macOS平台特殊优化 - 视觉效果增强 */
@supports (-webkit-backdrop-filter: blur()) {
  .settings-overlay {
    backdrop-filter: blur(8px);
  }

  .settings-dialog {
    backdrop-filter: blur(20px);
    background: rgba(245, 247, 250, 0.95);
  }
}

/* 高DPI显示器优化 */
@media (-webkit-min-device-pixel-ratio: 2), (min-resolution: 192dpi) {
  .settings-dialog {
    border: 0.5px solid transparent;
  }
  
  .settings-header {
    border-bottom-width: 0.5px;
  }
  
  .settings-footer {
    border-top-width: 0.5px;
  }
  
  .switch .slider {
    border: 0.5px solid transparent;
  }
  
  .number-button,
  .shortcut-input {
    border-width: 0.5px;
  }
}

/* 暗色模式支持 */
@media (prefers-color-scheme: dark) {
  .settings-dialog {
    --bg-color: #1a1a1a;
    --border-color: #2d2d2d;
    --text-primary: #e6e6e6;
    --text-secondary: #999999;
    --primary-color: #2c7a7b;
    --primary-hover: #256d6d;
    --switch-bg: #4a4a4a;
    --button-bg: #2d2d2d;
    --input-bg: #2d2d2d;
    --hover-bg: rgba(255, 255, 255, 0.1);
    --error-color: #f87171;
    --error-bg: #3a1a1a;
    --disabled-bg: #4a5568;
    --permission-bg: #222e30;
    --permission-border: #3b5051;
    --permission-help: #bac9cd;
    --permission-heading: #dce9ea;
    --permission-pending-bg: #433729;
    --permission-pending-text: #efd0a1;
    --permission-accent-bg: #314b4a;
    --permission-accent-text: #bce4df;
    --permission-accent-hover: #3b5a58;
    --permission-note-icon: #a2b4b9;
  }
  
  /* 暗色模式下的响应式优化 */
  @media (max-width: 480px) {
    .settings-dialog {
      background: rgba(26, 26, 26, 0.95);
    }
    
    .settings-overlay {
      background: rgba(0, 0, 0, 0.7);
    }
  }
}

</style>
