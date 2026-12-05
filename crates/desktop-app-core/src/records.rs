//! 本地查询和页面 DTO 适配。数据库自增 ID 通过 IPC 以字符串传输，避免 JS 整数精度损失。
use std::{collections::HashMap,path::{Path,PathBuf}};
use clip_core::{domain::clip::{ClipRecord,ClipRecordResource,TEXT_TYPE,IMAGE_TYPE,FILE_TYPE,DIRECTORY_TYPE},errors::{AppError,AppResult},repositories::ClipRecordRepository};
use crate::{LocalContext,dto::*};
use clip_core::storage::{RecordWriteHook, SqliteClipRecordRepository};

/// 将 IPC 十进制字符串还原成正整数主键，拒绝空值、负数和溢出值。
pub fn parse_id(value:&str)->AppResult<i64>{
    value.parse::<i64>().ok().filter(|id|*id>0).ok_or_else(||AppError::Config("记录 ID 无效".into()))
}

/// 受管路径必须位于资源根内，外部引用只读取，不授予删除权限。
pub fn resolve_resource(local:&LocalContext,resource:&ClipRecordResource)->AppResult<PathBuf>{
    if resource.storage_kind=="reference"{
        let path=PathBuf::from(&resource.path);
        if !path.is_absolute(){return Err(AppError::Config("外部资源路径必须为绝对路径".into()));}
        return Ok(path);
    }
    if resource.storage_kind!="managed" || Path::new(&resource.path).is_absolute(){return Err(AppError::Config("资源存储路径无效".into()));}
    let relative = Path::new(&resource.path);
    if !relative.components().all(|part| matches!(part, std::path::Component::Normal(_)))
        || resource.path.split(['/', '\\']).any(|part| part == "..")
    {
        return Err(AppError::Config("资源路径越界".into()));
    }
    let roots: Vec<_> = if relative.starts_with("files") {
        local.file_backup_roots()
    } else {
        local.resources_dir().into_iter().collect()
    };
    let mut missing = None;
    for root in roots.into_iter().filter(|root| root.is_absolute()) {
        let path = root.join(relative);
        if !path.exists() {
            missing.get_or_insert(path);
            continue;
        }
        let base = root.canonicalize()?;
        if path.canonicalize()?.starts_with(&base) {
            return Ok(path);
        }
        return Err(AppError::Config("资源路径越界".into()));
    }
    missing.ok_or_else(|| AppError::Config("资源目录不可用".into()))
}

/// 本地记录业务入口。负责校验和页面数据转换，系统剪贴板操作由桌面层执行。
pub struct ClipRecordService<'a>{context:&'a LocalContext,repository:&'a dyn ClipRecordRepository}
impl<'a> ClipRecordService<'a>{
    /// 从同一个应用上下文取得仓储、解密器和搜索索引。
    pub fn new(context:&'a LocalContext)->Self{Self{context,repository:context.repositories().clip_records()}}
    /// 查询一页轻量记录；有关键词时先搜候选 ID，再回查数据库排序分页。
    pub async fn query_clip_records_with<T>(
        &self, param: QueryParam, view: impl Fn(&ClipRecord, ClipRecordLiteDTO) -> T,
    ) -> AppResult<RecordPage<T>> {
        let limit = param.size.checked_add(1).filter(|&limit| limit > 1)
            .ok_or_else(|| AppError::Config("每页条数无效".into()))?;
        let after = param.after.as_ref().map(RecordCursor::position).transpose()?;
        // 与记录写入及其索引更新互斥，保证搜索候选与记录来自一致状态。
        let _guard = self.context.record_write_lock().lock().await;
        let mut records=if let Some(search)=param.search.as_deref().filter(|search|!search.is_empty()){
            let ids=self.context.search_engine().search(search).await;
            self.repository.list_by_ids(&ids,limit,after).await?
        }else{self.repository.list(limit,after).await?};
        let next_cursor = if records.len() == limit as usize {
            records.pop();
            records.last().map(|record| RecordCursor::from(record.position()))
        } else {
            None
        };
        drop(_guard);
        Ok(RecordPage { records: self.views(&records, view)?, next_cursor })
    }

    /// 只读取指定 ID，沿用完整搜索索引匹配，避免用截断预览判断。
    pub async fn query_changed_records<T>(
        &self, mut query: RecordChangesQuery, view: impl Fn(&ClipRecord, ClipRecordLiteDTO) -> T,
    ) -> AppResult<Vec<T>> {
        let _guard = self.context.record_write_lock().lock().await;
        if let Some(search) = query.search.as_deref().filter(|search| !search.is_empty()) {
            let matching: std::collections::HashSet<_> =
                self.context.search_engine().search(search).await.into_iter().collect();
            query.ids.retain(|id| matching.contains(id));
        }
        let limit = i32::try_from(query.ids.len()).map_err(|_| AppError::Config("记录数量超出范围".into()))?;
        let records = self.repository.list_by_ids(&query.ids, limit, None).await?;
        drop(_guard);
        self.views(&records, view)
    }

    fn views<T>(&self, records: &[ClipRecord], view: impl Fn(&ClipRecord, ClipRecordLiteDTO) -> T) -> AppResult<Vec<T>> {
        records.iter().map(|record| self.to_dto(record).map(|dto| view(record, dto))).collect()
    }
    /// 转换成原有页面协议：保留 Text/Image/File 名称，隐藏存储层细节。
    fn to_dto(&self,record:&ClipRecord)->AppResult<ClipRecordLiteDTO>{
        let mut content;let mut truncated=false;let mut length=None;let mut file_info=vec![];
        let kind=match record.r#type.as_str(){
            TEXT_TYPE=>{
                content=self.context.decoder().decode(record.content.as_deref().ok_or_else(||AppError::Config("文本内容缺失".into()))?)?;
                // 列表最多返回 8KB 预览；截断点退到 UTF-8 字符边界，避免切坏中文。
                if content.len()>8*1024{length=Some(content.len());let mut end=8*1024;while !content.is_char_boundary(end){end-=1;}content.truncate(end);truncated=true;}
                "Text"
            }
            IMAGE_TYPE=>{content=record.resources.first().map(|resource|resource.path.clone()).unwrap_or_default();"Image"}
            FILE_TYPE|DIRECTORY_TYPE=>{
                // 资源名用 JSON 数组表达，同名文件仍通过 resource_id 区分。
                content=serde_json::to_string(&record.resources.iter().map(|resource|&resource.display_name).collect::<Vec<_>>())?;
                file_info=record.resources.iter().map(|resource|{
                    // 实时检查资源是否还在；缺失返回 -1，列表仍可展示该历史记录。
                    let size=resolve_resource(self.context,resource).ok().and_then(|path|std::fs::metadata(path).ok()).map(|meta|meta.len().min(i64::MAX as u64) as i64).unwrap_or(-1);
                    FileInfo{resource_id:resource.id.to_string(),path:resource.display_name.clone(),size,
                        r#type:if resource.resource_kind=="directory"{"directory".into()}else{Path::new(&resource.display_name).extension().and_then(|ext|ext.to_str()).unwrap_or("unknown").to_lowercase()}}
                }).collect();"File"
            }
            _=>return Err(AppError::Config("记录类型无效".into())),
        };
        // IPC 的 ID 使用字符串，避免前端 number 无法精确表示较大的 i64。
        Ok(ClipRecordLiteDTO{id:record.id.to_string(),r#type:kind.into(),content,created:record.last_copied_at.max(0) as u64,pinned_flag:record.pinned,sort_order:record.sort_order.to_string(),file_info,
            content_truncated:truncated,original_content_length:length,has_image:record.r#type==IMAGE_TYPE})
    }
    /// 只为真实存在的图片返回校验后的路径，前端按需加载图片文件。
    pub async fn get_image_path(&self,id:&str)->AppResult<ImagePathInfo>{
        let record=self.required(id).await?;
        if record.r#type!=IMAGE_TYPE{return Err(AppError::Config("记录不是图片类型".into()));}
        let resource=record.resources.first().ok_or_else(||AppError::Config("图片资源缺失".into()))?;
        let path=resolve_resource(self.context,resource)?;
        if !path.is_file(){return Err(AppError::Config("图片文件不存在".into()));}
        Ok(ImagePathInfo{id:record.id.to_string(),file_path:path.to_string_lossy().into_owned(),protocol_url:String::new()})
    }
    /// 批量返回可用图片信息；单张图片缺失时跳过，不影响其他图片。
    pub async fn get_image_info_batch(&self,ids:Vec<String>)->AppResult<HashMap<String,ImageInfo>>{
        let mut result=HashMap::new();
        for id in ids{
            if let Ok(image)=self.get_image_path(&id).await{
                if let Ok(meta)=std::fs::metadata(&image.file_path){result.insert(id,ImageInfo{path:image.file_path,size:meta.len(),width:None,height:None});}
            }
        }Ok(result)
    }
    /// 用户展开文本时再解密返回全文，不使用列表中被截断的预览。
    pub async fn get_full_text_content(&self,id:String)->AppResult<FullContentResponse>{
        let record=self.required(&id).await?;
        if record.r#type!=TEXT_TYPE{return Err(AppError::Config("记录类型不是文本".into()));}
        let content=self.context.decoder().decode(record.content.as_deref().ok_or_else(||AppError::Config("文本内容缺失".into()))?)?;
        Ok(FullContentResponse{id:record.id.to_string(),content_length:content.len(),content})
    }
    /// 校验主键并切换置顶；与采集、删除共用锁，保持记录状态一致。
    pub async fn set_pinned(&self,id:&str,pinned:i32)->AppResult<String>{
        let _guard=self.context.capture_lock.lock().await;
        self.repository.set_pinned(parse_id(id)?,pinned).await?;Ok(String::new())
    }
    /// 物理删除记录；数据库提交成功后再移除索引并回收受管缓存。
    pub async fn delete_record(&self,id:String)->AppResult<String>{
        self.delete_record_with(id, None).await
    }

    /// 允许扩展随本地删除完成同库写入。索引和缓存始终等到提交成功再清理。
    pub async fn delete_record_with(
        &self, id: String, hook: Option<&dyn RecordWriteHook>,
    ) -> AppResult<String> {
        let _guard = self.context.capture_lock.lock().await;
        let id = parse_id(&id)?;
        let deleted = if let Some(hook) = hook {
            SqliteClipRecordRepository::new(self.context.db().clone()).delete_with(id, Some(hook)).await?
        } else {
            self.repository.delete(id).await?
        };
        if let Some(record) = deleted {
            finish_record_removal(self.context, &record).await;
            self.context.notify_record_changes(RecordChanges {
                upserted_ids: vec![],
                removed_ids: vec![record.id.to_string()],
            });
        }
        Ok(String::new())
    }
    /// 读取必须存在的记录，统一处理非法 ID 和记录已删除的情况。
    async fn required(&self,id:&str)->AppResult<ClipRecord>{
        self.repository.find_by_id(parse_id(id)?).await?.ok_or_else(||AppError::Config("记录不存在".into()))
    }
}

/// 数据库提交后清理索引和受管缓存。索引故障不改变已完成的删除结果。
pub async fn finish_record_removal(context: &LocalContext, record: &ClipRecord) {
    if let Err(error) = context.search_engine().remove(&[record.id.to_string()]).await {
        log::error!("移除已删除记录的搜索索引失败，ID: {}，错误: {}", record.id, error);
    }
    crate::cleanup::delete_managed_resources(context, record).await;
}
