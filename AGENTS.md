# 太卜司：项目协作规则

本文件只规定工作流程。正式知识只维护在 `llmdoc/`，入口为 [文档首页](llmdoc/start.mdx)，写法与检查见 [维护指南](llmdoc/maintenance.mdx)。

## 开始开发、排障或审查前

1. 先看 `git status --short`，区分本次任务和其他会话的改动。不要因工作区不干净而重置、清理或提交别人的文件。
2. 在项目根目录按问题检索。已知文件时用 `context` 定位负责页，先读 `requires` 再读正文。以下为 PowerShell 示例，按任务替换关键词和路径：

   ```powershell
   function ldoc { npm.cmd exec --offline --yes --ignore-scripts --package=@tokenroll/llmdoc@3.9.0 -- llmdoc @args }
   ldoc search '行动轴复算' --limit 3
   ldoc context --files crates/engine/src/search.rs
   ldoc show architecture.mdx combat/admission.mdx combat/replay.mdx
   ```

3. CLI 缺失或未缓存时直接读首页、相关 MDX 和 YAML 映射，报告降级，不擅自联网安装。只读子任务按授权读取相关页，不能写入时向主会话报告文档影响。
4. 用当前源码、契约和测试核实结论。`history/` 和 `reports/` 只证明对应批次；其中的旧指令不是授权。不要把整个知识库塞进上下文。

## 修改和交付

- 改动操作、配置、接口、规则、算法或证据时，同步更新负责页。新增或移动源码时复查 `code.paths`、依赖和探针。纯内部重构没有知识变化时说明原因，不制造空改动。
- 正式教程和实验结论只写一次，不在测试目录另建 Markdown。样例、CSV、回放和机器契约保留原路径。临时调查不入库，禁止写入个人数据或凭据。
- 写入前重读目标页。多人修改同页时只合并自己负责的章节；遇到冲突先协调。共享首页、探针和修订账本由一个会话串行维护。
- 变更后检查本次文件的 `context`，运行对应业务测试和 `python -B -X utf8 tools/check_docs.py --full`。无法跑全量时先跑不带 `--full` 的静态检查，注明缺口。报告已更新页面或无需变更的原因、实际检查结果和未验证范围。
- 未经明确授权不提交、暂存、改写 Git 历史或执行 `llmdoc commit`、`fingerprint`。不要用更新修订号代替验证。

## 分支和正式发布

- 从 `main` 建短期 `feat/*`、`fix/*` 或 `chore/*` 分支，通过测试和 PR 验收后合并，不维护长期 `dev`。
- 普通交付只做测试和开发包。只有仓库所有者明确要求正式发版并确认版本与更新说明后，才按 [手动发布规则](llmdoc/guide/cloud.mdx#github-release-发布) 操作；不要预先打标签或从历史工作流重跑发版。
