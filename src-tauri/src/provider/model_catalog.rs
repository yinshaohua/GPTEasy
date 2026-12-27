use serde::Serialize;

use super::reasoning_capability::{
    CapabilityState, CodexMetadataSnapshot, ReasoningCapability, merge_exact,
};

/// Uniform client defaults; these do not claim measured provider capacity.
pub(crate) const CONTEXT_POLICY_ID: &str = "uniform-context-v1";
pub(crate) const DEFAULT_CONTEXT_WINDOW: u64 = 272_000;
pub(crate) const DEFAULT_MAX_CONTEXT_WINDOW: u64 = 872_000;
pub(crate) const DEFAULT_EFFECTIVE_CONTEXT_WINDOW_PERCENT: u8 = 95;
pub(crate) const DEFAULT_AUTO_COMPACT_TOKEN_LIMIT: Option<u64> = None;
const OPENAI_FIVE_EFFORT_MODEL_IDS: &[&str] = &["gpt-6.2-sol", "gpt-6.2-astra", "gpt-6.1-sol"];

pub(crate) fn context_budget_summary() -> String {
    format!(
        "全部模型采用统一默认上下文 {} token，最大窗口元数据 {} token，可用比例 {}%；自动压缩阈值由 Codex 推导。应用时迁移旧根级容量设置，运行中的 Codex 需重启后生效。",
        DEFAULT_CONTEXT_WINDOW,
        DEFAULT_MAX_CONTEXT_WINDOW,
        DEFAULT_EFFECTIVE_CONTEXT_WINDOW_PERCENT
    )
}

pub(crate) fn context_audit_details() -> String {
    let auto_compact =
        serde_json::to_string(&DEFAULT_AUTO_COMPACT_TOKEN_LIMIT).expect("default limit");
    format!(
        "context_policy={CONTEXT_POLICY_ID}; context_window={DEFAULT_CONTEXT_WINDOW}; max_context_window={DEFAULT_MAX_CONTEXT_WINDOW}; effective_context_window_percent={DEFAULT_EFFECTIVE_CONTEXT_WINDOW_PERCENT}; auto_compact_limit={auto_compact}"
    )
}

/// The on-disk catalog format consumed by Codex's `model_catalog_json` option.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct ModelCatalog {
    pub models: Vec<ModelCatalogEntry>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct ModelCatalogEntry {
    pub slug: String,
    pub display_name: String,
    pub description: String,
    pub default_reasoning_level: Option<String>,
    pub supported_reasoning_levels: Vec<ReasoningLevel>,
    pub shell_type: &'static str,
    pub visibility: &'static str,
    pub supported_in_api: bool,
    pub priority: i32,
    pub support_verbosity: bool,
    pub default_verbosity: Option<&'static str>,
    pub input_modalities: [&'static str; 2],
    pub supports_image_detail_original: bool,
    pub supports_parallel_tool_calls: bool,
    pub truncation_policy: TruncationPolicy,
    pub experimental_supported_tools: Vec<String>,
    pub base_instructions: String,
    pub context_window: u64,
    pub max_context_window: u64,
    pub effective_context_window_percent: u8,
    pub auto_compact_token_limit: Option<u64>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct TruncationPolicy {
    pub mode: &'static str,
    pub limit: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct ReasoningLevel {
    pub effort: String,
    pub description: String,
}

/// Compatibility wrapper for callers that do not have a trusted Codex snapshot.
#[cfg(test)]
pub(crate) fn render(
    discovered_models: &[String],
    default_model: &str,
) -> Result<Vec<u8>, serde_json::Error> {
    render_with_snapshot(discovered_models, default_model, None)
}

/// Render the catalog using only exact model metadata from a version-bound snapshot.
///
/// A missing, stale, failed, or non-native snapshot deliberately keeps the old explicit
/// unknown-model representation. No model/vendor name is used as a capability hint.
pub(crate) fn render_with_snapshot(
    discovered_models: &[String],
    default_model: &str,
    snapshot: Option<&CodexMetadataSnapshot>,
) -> Result<Vec<u8>, serde_json::Error> {
    render_for_environment(discovered_models, default_model, snapshot, "native")
}

pub(crate) fn render_for_environment(
    discovered_models: &[String],
    default_model: &str,
    snapshot: Option<&CodexMetadataSnapshot>,
    environment: &str,
) -> Result<Vec<u8>, serde_json::Error> {
    let mut ids = discovered_models
        .iter()
        .map(|model| model.trim())
        .filter(|model| !model.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if !ids.iter().any(|model| model == default_model) {
        ids.push(default_model.to_owned());
    }
    ids.sort_by_key(|model| model.to_ascii_lowercase());
    ids.dedup();
    // 快照必须完整覆盖本次目录的全部模型；部分覆盖时统一降级，避免用户看到
    // 同一份目录中一部分模型有档位、另一部分模型却被误认为未知。
    let trusted_snapshot =
        snapshot.filter(|snapshot| snapshot.covers_models_in_environment(&ids, environment));
    let entries = ids
        .into_iter()
        .map(|model| {
            let capability = trusted_snapshot
                .and_then(|snapshot| snapshot.capability_for(&model))
                .map(|codex| merge_exact(Some(&codex), None, None));
            entry(model, capability.as_ref())
        })
        .collect();
    serde_json::to_vec_pretty(&ModelCatalog { models: entries })
}

fn entry(slug: String, capability: Option<&ReasoningCapability>) -> ModelCatalogEntry {
    let display_name = slug.replace(['-', '_'], " ");
    let (description, default_reasoning_level, supported_reasoning_levels) =
        capability_fields_for_model(&slug, capability);
    ModelCatalogEntry {
        description,
        display_name,
        default_reasoning_level,
        supported_reasoning_levels,
        slug,
        shell_type: "default",
        visibility: "list",
        supported_in_api: true,
        priority: 1,
        support_verbosity: false,
        default_verbosity: None,
        input_modalities: ["text", "image"],
        supports_image_detail_original: false,
        supports_parallel_tool_calls: false,
        truncation_policy: TruncationPolicy {
            mode: "tokens",
            limit: 10_000,
        },
        experimental_supported_tools: Vec::new(),
        base_instructions: String::new(),
        context_window: DEFAULT_CONTEXT_WINDOW,
        max_context_window: DEFAULT_MAX_CONTEXT_WINDOW,
        effective_context_window_percent: DEFAULT_EFFECTIVE_CONTEXT_WINDOW_PERCENT,
        auto_compact_token_limit: DEFAULT_AUTO_COMPACT_TOKEN_LIMIT,
    }
}

pub(crate) const FALLBACK_DESCRIPTION: &str =
    "未识别精确模型；使用 GPTEasy OpenAI 兼容档位 v1，非供应商能力声明";

fn capability_fields(
    capability: Option<&ReasoningCapability>,
) -> (String, Option<String>, Vec<ReasoningLevel>) {
    let Some(capability) = capability else {
        return compatibility_effort_fields("供应商已发现模型，Codex 推理能力未知");
    };
    match capability.state {
        CapabilityState::KnownNonEmpty => (
            "Codex 已验证精确模型推理元数据".to_owned(),
            capability
                .default_level
                .as_deref()
                .map(|level| if level == "low" { "high" } else { level }.to_owned()),
            capability
                .levels
                .iter()
                .map(|effort| ReasoningLevel {
                    effort: effort.clone(),
                    description: format!("Codex 声明的 {effort} 推理档位"),
                })
                .collect(),
        ),
        CapabilityState::KnownEmpty => (
            "Codex 已验证精确模型没有推理档位".to_owned(),
            None,
            Vec::new(),
        ),
        CapabilityState::NotFound => compatibility_effort_fields(FALLBACK_DESCRIPTION),
        CapabilityState::ProbeFailed => compatibility_effort_fields(
            "供应商已发现模型，Codex 元数据探测失败；使用未验证兼容档位",
        ),
        CapabilityState::Conflict => ("推理能力来源冲突，未生成档位".to_owned(), None, Vec::new()),
    }
}

fn compatibility_effort_fields(description: &str) -> (String, Option<String>, Vec<ReasoningLevel>) {
    (
        description.to_owned(),
        Some("high".to_owned()),
        ["low", "medium", "high", "xhigh"]
            .map(|effort| ReasoningLevel {
                effort: effort.to_owned(),
                description: format!("GPTEasy OpenAI-compatible {effort} effort (unverified)"),
            })
            .to_vec(),
    )
}

fn capability_fields_for_model(
    model_id: &str,
    capability: Option<&ReasoningCapability>,
) -> (String, Option<String>, Vec<ReasoningLevel>) {
    // Most unrecognized models use the generic OpenAI-compatible range. These exact
    // OpenAI models have a documented additional `max` option. Explicit empty/conflicting
    // metadata remains authoritative.
    if OPENAI_FIVE_EFFORT_MODEL_IDS.contains(&model_id)
        && capability.is_none_or(|value| {
            matches!(
                value.state,
                CapabilityState::NotFound | CapabilityState::ProbeFailed
            )
        })
    {
        return (
            "OpenAI documented reasoning-effort compatibility profile".to_owned(),
            Some("high".to_owned()),
            ["low", "medium", "high", "xhigh", "max"]
                .map(|effort| ReasoningLevel {
                    effort: effort.to_owned(),
                    description: format!("OpenAI-supported {effort} reasoning effort"),
                })
                .to_vec(),
        );
    }
    capability_fields(capability)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::reasoning_capability::{
        CapabilitySource, CodexModelMetadata, SNAPSHOT_SCHEMA_VERSION, SnapshotStatus,
    };

    #[test]
    fn catalog_uses_high_instead_of_low_and_uniform_context_defaults() {
        let snapshot = snapshot(vec![CodexModelMetadata {
            model_id: "model-a".to_owned(),
            state: CapabilityState::KnownNonEmpty,
            default_reasoning_effort: Some("low".to_owned()),
            supported_reasoning_efforts: vec!["low".to_owned(), "high".to_owned()],
            source: CapabilitySource::CodexBuiltin,
            source_id: "codex.model/list".to_owned(),
        }]);
        let bytes = render_with_snapshot(&["model-a".to_owned()], "model-a", Some(&snapshot))
            .expect("catalog");
        let value: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
        let model = &value["models"][0];
        assert_eq!(model["default_reasoning_level"], "high");
        assert_context_defaults(&value);
    }

    fn assert_context_defaults(value: &serde_json::Value) {
        for model in value["models"].as_array().expect("models") {
            assert_eq!(model["context_window"], 272_000);
            assert_eq!(model["max_context_window"], 872_000);
            assert_eq!(model["effective_context_window_percent"], 95);
            assert_eq!(
                model.get("auto_compact_token_limit"),
                Some(&serde_json::Value::Null)
            );
        }
    }

    #[test]
    fn unknown_models_expose_compatibility_efforts_across_all_environments() {
        for environment in ["native", "wsl", "linux"] {
            let bytes = render_for_environment(
                &[
                    "vendor-model-a".into(),
                    "gpt-6.2-sol".into(),
                    "gpt-6.2-astra".into(),
                    "gpt-6.1-sol".into(),
                ],
                "vendor-model-a",
                None,
                environment,
            )
            .expect("catalog");
            let value: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
            for model_id in [
                "vendor-model-a",
                "gpt-6.2-sol",
                "gpt-6.2-astra",
                "gpt-6.1-sol",
            ] {
                let model = value["models"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|item| item["slug"] == model_id)
                    .expect("model entry");
                let efforts = model["supported_reasoning_levels"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|item| item["effort"].as_str().unwrap())
                    .collect::<Vec<_>>();
                if OPENAI_FIVE_EFFORT_MODEL_IDS.contains(&model_id) {
                    assert_eq!(
                        efforts,
                        ["low", "medium", "high", "xhigh", "max"],
                        "{model_id}"
                    );
                } else {
                    assert_eq!(efforts, ["low", "medium", "high", "xhigh"], "{model_id}");
                }
                assert_eq!(model["default_reasoning_level"], "high", "{model_id}");
            }
        }
    }

    #[test]
    fn explicit_no_effort_capability_remains_empty() {
        let snapshot = snapshot(vec![CodexModelMetadata {
            model_id: "no-reasoning-model".to_owned(),
            state: CapabilityState::KnownEmpty,
            default_reasoning_effort: None,
            supported_reasoning_efforts: Vec::new(),
            source: CapabilitySource::CodexBuiltin,
            source_id: "codex.model/list".to_owned(),
        }]);
        let bytes = render_with_snapshot(
            &["no-reasoning-model".to_owned()],
            "no-reasoning-model",
            Some(&snapshot),
        )
        .expect("catalog");
        let value: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
        assert_eq!(
            value["models"][0]["supported_reasoning_levels"],
            serde_json::json!([])
        );
    }

    #[test]
    fn defaults_cover_all_environments_without_a_trusted_snapshot() {
        for environment in ["native", "wsl", "linux"] {
            for status in [SnapshotStatus::Complete, SnapshotStatus::ProbeFailed] {
                let mut metadata = snapshot(Vec::new());
                metadata.status = status;
                let bytes = render_for_environment(
                    &[
                        "unknown".into(),
                        "gpt-6.1-sol".into(),
                        "unknown".into(),
                        " ".into(),
                    ],
                    "default-only",
                    Some(&metadata),
                    environment,
                )
                .expect("catalog");
                let value: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
                assert_eq!(value["models"].as_array().unwrap().len(), 3);
                assert_context_defaults(&value);
            }
            let bytes =
                render_for_environment(&["unknown".into()], "default-only", None, environment)
                    .expect("catalog");
            assert_context_defaults(&serde_json::from_slice(&bytes).expect("json"));
        }
    }

    #[test]
    #[ignore = "requires GPTEASY_REAL_CODEX pointing to a real supported Codex executable and Node.js"]
    fn real_codex_loads_generated_context_and_auto_compacts() {
        let executable = std::env::var("GPTEASY_REAL_CODEX").expect("select Codex executable");
        let directory = tempfile::tempdir().expect("isolated catalog");
        let path = directory.path().join("catalog.json");
        std::fs::write(
            &path,
            render(
                &["gpteasy-context-fixture".into()],
                "gpteasy-context-default",
            )
            .expect("catalog"),
        )
        .expect("write catalog");
        let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../scripts/test-codex-context-budget.mjs");
        let mut command = std::process::Command::new("node");
        command.arg(script).arg(executable).arg(path);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        let output = command.output().expect("run offline Codex acceptance");
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        println!("{}", String::from_utf8_lossy(&output.stdout));
    }

    fn snapshot(models: Vec<CodexModelMetadata>) -> CodexMetadataSnapshot {
        CodexMetadataSnapshot {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            target_environment: "native".to_owned(),
            codex_version: Some("0.160.1".to_owned()),
            executable_fingerprint: Some("sha256:test".to_owned()),
            observed_at_epoch_seconds: 1,
            status: SnapshotStatus::Complete,
            models,
        }
    }

    #[test]
    fn unknown_models_are_listed_with_unverified_compatibility_efforts() {
        let bytes = render(&["vendor-model".to_owned()], "vendor-model").expect("json");
        let value: serde_json::Value = serde_json::from_slice(&bytes).expect("catalog");
        let model = &value["models"][0];
        assert_eq!(model["slug"], "vendor-model");
        assert_eq!(model["description"], "供应商已发现模型，Codex 推理能力未知");
        assert_eq!(model["default_reasoning_level"], "high");
        assert_eq!(
            model["supported_reasoning_levels"]
                .as_array()
                .unwrap()
                .iter()
                .map(|item| item["effort"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["low", "medium", "high", "xhigh"]
        );
    }

    #[test]
    fn exact_codex_metadata_populates_only_the_exact_model() {
        let snapshot = snapshot(vec![
            CodexModelMetadata {
                model_id: "gpt-6.1-sol".to_owned(),
                state: CapabilityState::KnownNonEmpty,
                default_reasoning_effort: Some("medium".to_owned()),
                supported_reasoning_efforts: vec![
                    "low".to_owned(),
                    "medium".to_owned(),
                    "xhigh".to_owned(),
                ],
                source: CapabilitySource::CodexBuiltin,
                source_id: "codex.model/list".to_owned(),
            },
            CodexModelMetadata {
                model_id: "gpt-6.1-sol-preview".to_owned(),
                state: CapabilityState::NotFound,
                default_reasoning_effort: None,
                supported_reasoning_efforts: Vec::new(),
                source: CapabilitySource::CodexBuiltin,
                source_id: "codex.model/list".to_owned(),
            },
        ]);
        let bytes = render_with_snapshot(
            &["gpt-6.1-sol".to_owned(), "gpt-6.1-sol-preview".to_owned()],
            "gpt-6.1-sol",
            Some(&snapshot),
        )
        .expect("json");
        let value: serde_json::Value = serde_json::from_slice(&bytes).expect("catalog");
        assert_context_defaults(&value);
        let models = value["models"].as_array().expect("models");
        let known = models
            .iter()
            .find(|model| model["slug"] == "gpt-6.1-sol")
            .expect("known model");
        assert_eq!(known["default_reasoning_level"], "medium");
        assert_eq!(
            known["supported_reasoning_levels"],
            serde_json::json!([
                {"effort":"low","description":"Codex 声明的 low 推理档位"},
                {"effort":"medium","description":"Codex 声明的 medium 推理档位"},
                {"effort":"xhigh","description":"Codex 声明的 xhigh 推理档位"}
            ])
        );
        let preview = models
            .iter()
            .find(|model| model["slug"] == "gpt-6.1-sol-preview")
            .expect("provider-only model");
        assert_eq!(preview["default_reasoning_level"], "high");
        assert_eq!(
            preview["supported_reasoning_levels"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v["effort"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["low", "medium", "high", "xhigh"]
        );
    }

    #[test]
    fn gpt_63_catalog_keeps_all_codex_declared_efforts_including_max() {
        let metadata = CodexModelMetadata {
            model_id: "gpt-6.3-astra".to_owned(),
            state: CapabilityState::KnownNonEmpty,
            default_reasoning_effort: Some("high".to_owned()),
            supported_reasoning_efforts: vec![
                "low".to_owned(),
                "medium".to_owned(),
                "high".to_owned(),
                "xhigh".to_owned(),
                "max".to_owned(),
            ],
            source: CapabilitySource::CodexBuiltin,
            source_id: "codex.model/list".to_owned(),
        };
        let bytes = render_with_snapshot(
            &["gpt-6.3-astra".to_owned()],
            "gpt-6.3-astra",
            Some(&snapshot(vec![metadata])),
        )
        .expect("catalog");
        let value: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
        let model = &value["models"][0];

        assert_eq!(model["slug"], "gpt-6.3-astra");
        assert_eq!(model["default_reasoning_level"], "high");
        assert_eq!(
            model["supported_reasoning_levels"]
                .as_array()
                .expect("levels")
                .iter()
                .map(|level| level["effort"].as_str().expect("effort"))
                .collect::<Vec<_>>(),
            ["low", "medium", "high", "xhigh", "max"]
        );
    }

    #[test]
    fn partial_snapshot_downgrades_every_model_instead_of_mixing_trust() {
        let snapshot = snapshot(vec![CodexModelMetadata {
            model_id: "gpt-6.1-sol".to_owned(),
            state: CapabilityState::KnownNonEmpty,
            default_reasoning_effort: Some("high".to_owned()),
            supported_reasoning_efforts: vec!["high".to_owned()],
            source: CapabilitySource::CodexBuiltin,
            source_id: "codex.model/list".to_owned(),
        }]);
        let bytes = render_with_snapshot(
            &["gpt-6.1-sol".to_owned(), "provider-only".to_owned()],
            "gpt-6.1-sol",
            Some(&snapshot),
        )
        .expect("json");
        let value: serde_json::Value = serde_json::from_slice(&bytes).expect("catalog");
        for model in value["models"].as_array().expect("models") {
            assert_eq!(model["default_reasoning_level"], "high");
            assert_eq!(
                model["supported_reasoning_levels"]
                    .as_array()
                    .expect("levels")
                    .iter()
                    .map(|item| item["effort"].as_str().unwrap())
                    .collect::<Vec<_>>(),
                if model["slug"] == "gpt-6.1-sol" {
                    vec!["low", "medium", "high", "xhigh", "max"]
                } else {
                    vec!["low", "medium", "high", "xhigh"]
                }
            );
        }
    }

    #[test]
    fn known_empty_and_not_found_remain_distinguishable() {
        let snapshot = snapshot(vec![
            CodexModelMetadata {
                model_id: "known-empty".to_owned(),
                state: CapabilityState::KnownEmpty,
                default_reasoning_effort: None,
                supported_reasoning_efforts: Vec::new(),
                source: CapabilitySource::CodexBuiltin,
                source_id: "codex.model/list".to_owned(),
            },
            CodexModelMetadata {
                model_id: "not-found".to_owned(),
                state: CapabilityState::NotFound,
                default_reasoning_effort: None,
                supported_reasoning_efforts: Vec::new(),
                source: CapabilitySource::CodexBuiltin,
                source_id: "codex.model/list".to_owned(),
            },
        ]);
        let bytes = render_with_snapshot(
            &["known-empty".to_owned(), "not-found".to_owned()],
            "known-empty",
            Some(&snapshot),
        )
        .expect("json");
        let value: serde_json::Value = serde_json::from_slice(&bytes).expect("catalog");
        let models = value["models"].as_array().expect("models");
        assert_eq!(models[0]["description"], "Codex 已验证精确模型没有推理档位");
        assert_eq!(models[1]["description"], FALLBACK_DESCRIPTION);
    }

    #[test]
    fn stale_or_non_native_snapshots_are_unknown() {
        let mut snapshot = snapshot(vec![CodexModelMetadata {
            model_id: "gpt-6.1-sol".to_owned(),
            state: CapabilityState::KnownNonEmpty,
            default_reasoning_effort: Some("high".to_owned()),
            supported_reasoning_efforts: vec!["high".to_owned()],
            source: CapabilitySource::CodexBuiltin,
            source_id: "codex.model/list".to_owned(),
        }]);
        snapshot.target_environment = "wsl".to_owned();
        let bytes =
            render_with_snapshot(&["gpt-6.1-sol".to_owned()], "gpt-6.1-sol", Some(&snapshot))
                .expect("json");
        let value: serde_json::Value = serde_json::from_slice(&bytes).expect("catalog");
        assert_eq!(
            value["models"][0]["supported_reasoning_levels"]
                .as_array()
                .expect("levels")
                .iter()
                .map(|item| item["effort"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["low", "medium", "high", "xhigh", "max"]
        );
    }

    #[test]
    fn every_model_optimistically_allows_text_and_image_without_original_detail() {
        let bytes = render(
            &["text-only-model".to_owned(), "known-gpt-model".to_owned()],
            "fallback-model",
        )
        .expect("json");
        let value: serde_json::Value = serde_json::from_slice(&bytes).expect("catalog");
        let models = value["models"].as_array().expect("models");

        assert_eq!(models.len(), 3);
        for model in models {
            assert_eq!(
                model["input_modalities"],
                serde_json::json!(["text", "image"])
            );
            assert_eq!(model["supports_image_detail_original"], false);
        }
    }

    #[test]
    fn unknown_models_get_unverified_efforts_without_name_inference() {
        let bytes = render_with_snapshot(
            &[
                "DeepSeek-R1".to_owned(),
                "gpt-5".to_owned(),
                "Claude-4".to_owned(),
            ],
            "DeepSeek-R1",
            None,
        )
        .expect("json");
        let value: serde_json::Value = serde_json::from_slice(&bytes).expect("catalog");
        for model in value["models"].as_array().expect("models") {
            assert_eq!(model["default_reasoning_level"], "high");
            assert_eq!(
                model["supported_reasoning_levels"]
                    .as_array()
                    .unwrap()
                    .len(),
                4
            );
        }
    }

    #[test]
    fn dayway_ds_compatibility_snapshot_renders_exact_deepseek_models() {
        let snapshot = snapshot(
            [
                ("deepseek-v4-flash", true),
                ("deepseek-v4-pro", true),
                ("deepseek-v4-pro-preview", false),
            ]
            .into_iter()
            .map(|(model_id, compatible)| CodexModelMetadata {
                model_id: model_id.to_owned(),
                state: if compatible {
                    CapabilityState::KnownNonEmpty
                } else {
                    CapabilityState::NotFound
                },
                default_reasoning_effort: compatible.then_some("high".to_owned()),
                supported_reasoning_efforts: if compatible {
                    vec!["low".to_owned(), "medium".to_owned(), "high".to_owned()]
                } else {
                    Vec::new()
                },
                source: if compatible {
                    CapabilitySource::VendorCompatibility
                } else {
                    CapabilitySource::CodexBuiltin
                },
                source_id: if compatible {
                    "dayway-ds-deepseek-effort-v1".to_owned()
                } else {
                    "codex.model/list".to_owned()
                },
            })
            .collect(),
        );
        let bytes = render_with_snapshot(
            &[
                "deepseek-v4-flash".to_owned(),
                "deepseek-v4-pro".to_owned(),
                "deepseek-v4-pro-preview".to_owned(),
            ],
            "deepseek-v4-pro",
            Some(&snapshot),
        )
        .expect("json");
        let value: serde_json::Value = serde_json::from_slice(&bytes).expect("catalog");
        for model_id in ["deepseek-v4-flash", "deepseek-v4-pro"] {
            let model = value["models"]
                .as_array()
                .expect("models")
                .iter()
                .find(|model| model["slug"] == model_id)
                .expect("compatible model");
            assert_eq!(model["default_reasoning_level"], "high");
            assert_eq!(
                model["supported_reasoning_levels"],
                serde_json::json!([
                    {"effort": "low", "description": "Codex 声明的 low 推理档位"},
                    {"effort": "medium", "description": "Codex 声明的 medium 推理档位"},
                    {"effort": "high", "description": "Codex 声明的 high 推理档位"}
                ])
            );
        }
        let preview = value["models"]
            .as_array()
            .expect("models")
            .iter()
            .find(|model| model["slug"] == "deepseek-v4-pro-preview")
            .expect("preview model");
        assert_eq!(preview["description"], FALLBACK_DESCRIPTION);
        assert_eq!(preview["default_reasoning_level"], "high");
    }
}
