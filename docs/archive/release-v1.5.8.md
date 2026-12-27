# GPTEasy v1.5.8 变更归档

## Codex 思考强度选择

- GPT-6.3 Astra 能力元数据保留 `low`、`medium`、`high`、`xhigh` 和 `max` 五种思考强度，默认值仍遵循 Codex 返回的模型元数据。
- 原生、WSL2 受管配置及 Bash/Zsh Linux 导出验证均接受 `max`；其它未知思考强度仍按既有安全策略拒绝。
- 增加模型目录、能力解析、思考强度校验、WSL2 配置识别和 Linux 导出回归覆盖。

## 交付范围

- Windows x64 当前用户安装包使用 updater 签名。Windows SmartScreen 可能显示提示。
- GitHub 是安装包与发布说明的权威来源；Gitee 在附件完成验证后同步相同安装包并更新正式清单。
- 本文不声明候选的人工测试或正式发布门禁已通过；请以绑定本次候选的实际结果为准。
