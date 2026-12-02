# 单机数据库

SQLite 启动时按当前结构创建两张业务表。文字内容使用 AES-GCM 加密存储。单机版的数据表定义位于 Rust 核心。 [表定义](../crates/clip-core/src/storage/schema.rs)

## clip_record

| 字段 | 含义 |
| --- | --- |
| `id` | 自增整数主键，供本地操作和资源关联 |
| `content_key` | 唯一内容键，重复复制时按它定位已有记录 |
| `type` | `text`、`image`、`files` 或 `directory` |
| `content` | 文本密文，资源类记录由资源表提供内容 |
| `created_at` | 首次入库时间，毫秒 |
| `last_copied_at` | 最近一次复制时间，毫秒 |
| `sort_order` | 本机列表顺序，在写事务内更新 |
| `pinned` | 置顶标记，部分唯一索引保证最多置顶一条 |

## clip_record_resource

| 字段 | 含义 |
| --- | --- |
| `id` | 自增整数主键，复制单文件时用它精确选择资源 |
| `record_id` | 关联 `clip_record.id`，删除记录时级联删除资源行 |
| `position` | 从 0 开始的资源顺序，与 `record_id` 联合唯一 |
| `display_name` | 文件或目录的显示名称 |
| `resource_kind` | `image`、`file` 或 `directory` |
| `storage_kind` | `managed` 为应用管理的副本，`reference` 为原件引用 |
| `path` | 副本使用资源目录相对路径，原件引用使用绝对路径 |
| `byte_size` | 资源字节数，无法获取时为空 |
| `content_hash` | 资源完整 SHA-256，目录等无内容摘要时为空 |

## 去重与删除

- 文本按完整 UTF-8 原文计算 SHA-256，再加密入库。图片按完整字节计算摘要。
- 单文件按完整内容参与去重。多文件按排序后的资源清单计算内容键，选择顺序变化时仍为同一条记录。目录按本机路径识别。
- 重复复制保留本地 ID 和首次入库时间，更新排序和资源。资源外键始终使用 `record_id`。IPC 用十进制字符串传递整数 ID，以保留精度。
- 单机删除和容量淘汰会物理删除记录与资源行，再清理搜索索引和受管副本。用户原件保留。跨端删除由自建版的同步表维护。 [云同步设计](cloud-sync-design.md)
