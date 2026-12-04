# GPTEasy v1.5.7 变更归档

## Codex 思考强度选择

- 能力目录对所有模型在能力数据缺失、Codex 返回 `NotFound` 或探测失败时生成 `low`、`medium`、`high`、`xhigh` 四个通用兼容档位，默认 `high`，并标记为未经供应商验证。
- 对 `gpt-6.2-sol`、`gpt-6.2-astra` 和 `gpt-6.1-sol`，兼容档位额外包含 `max`。
- Codex 明确报告无档位或能力来源冲突时保留空列表；精确探测到的能力和已登记供应商规则仍按其证据生成目录。
- Windows 原生 Codex（CLI 与桌面版共用目录）、WSL2 和 Linux 导出共用同一目录策略。
- 维护者已完成人工选择器测试并确认通过。正式 Windows 构建和自动发布门禁状态以本次候选结果为准。

## 交付范围

- Windows x64 当前用户安装包使用 updater 签名。Windows SmartScreen 可能显示提示。
- GitHub 是安装包与发布说明的权威来源；Gitee 在附件完成验证后同步相同安装包并更新正式清单。
