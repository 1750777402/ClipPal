//! 构建时处理版本配置，再交给 Tauri 生成权限和打包元数据。
/// 只在编译期间执行；生成的配置由薄启动壳嵌入，不打印其中的密钥。
fn main() {
    println!("cargo:rerun-if-changed=app.config.json5");
    // 按版本嵌入配置，避免单机产物携带未使用的云端地址和部署令牌。
    let source = std::fs::read_to_string("app.config.json5")
        .expect("无法读取 app.config.json5，请参考 app.config.example.json5 创建本机配置");
    let mut config: serde_json::Value = json5::from_str(&source)
        .unwrap_or_else(|_| panic!("app.config.json5 格式无效，请检查 JSON5 语法"));
    // 发布参数仅供打包脚本使用，单机版和自建版均无需将它们嵌入应用。
    config.as_object_mut().expect("应用配置必须是 JSON5 对象").remove("release");
    if std::env::var_os("CARGO_FEATURE_LOCAL").is_some() {
        // 单机版只需要本地加密配置，不把未启用的服务配置写进可执行文件。
        let local = config.get("app_secret").cloned().expect("缺少本地加密配置");
        config = serde_json::json!({"app_secret": local});
    }
    // 写 Cargo 专属输出目录，不覆盖开发者的原始 JSON5 配置。
    let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("缺少构建输出目录"));
    std::fs::write(output.join("packaged-config.json"), serde_json::to_vec(&config).expect("打包配置编码失败"))
        .expect("写入版本配置失败");
    tauri_build::build()
}
