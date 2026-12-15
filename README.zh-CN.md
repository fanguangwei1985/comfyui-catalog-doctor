# ComfyUI Catalog Doctor

一个本地优先的 Rust CLI，用于诊断 ComfyUI 节点目录体积和输入目录文件系统性能。

**状态：** 实验性原型，v0.6.0 开发中。与 Comfy-Org、OpenAI 或任何 ComfyUI 插件作者均无隶属或背书关系。

## 为什么做它

社区用户报告过：当输入目录包含数千个文件时，ComfyUI 的 `/object_info` 响应和输入文件枚举可能明显变慢。本工具尝试把两个问题拆开：

1. 节点目录本身是否过大，哪些节点定义或输入选项列表占用了最多 JSON 空间？
2. 当前机器或挂载文件系统读取 ComfyUI 输入目录需要多少时间？

检查现有目录时只读，不安装、不修改、不修补 ComfyUI。

## 功能

- 分析保存的 `/object_info` JSON，支持 UTF-8、UTF-8 BOM、UTF-16LE BOM、UTF-16BE BOM。
- 探测正在运行的 HTTP/HTTPS ComfyUI `/object_info` 接口。
- 排序展示最大的节点定义和输入选项列表。
- 对比两个节点目录快照，识别新增、删除和修改的节点定义。
- 对 UI 工作流和 API Prompt 做节点类型覆盖检查（不是完整图结构校验）。
- 使用预热轮次和轮换测量顺序，对比目录枚举、`DirEntry::file_type` 和逐文件 Metadata 调用耗时。
- Linux 和 Windows 下识别文件系统类型（包括 Windows 网络驱动器），不输出挂载点或服务器名称；保留原始样本，样本不足时不显示高分位数。
- 生成可重复使用的扁平合成 `.png` 占位文件目录。
- 输出机器可读 JSON 和独立 HTML 报告。
- 报告默认隐藏绝对路径和接口主机地址。
- 删除合成测试目录必须同时通过所有权标记校验并显式指定 `--confirm`。

## 编译

需要当前稳定版 Rust 工具链。

```powershell
cargo fmt --all -- --check
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
cargo build --release
```

Windows 可执行文件位于 `target/release/comfyui-catalog-doctor.exe`。

## 使用方法

### 分析保存的 ComfyUI 节点目录

```powershell
comfyui-catalog-doctor analyze --input "C:\ComfyUI\object_info.json" --top 20 --output catalog-report.json --html catalog-report.html
```

### 探测正在运行的 ComfyUI

```powershell
comfyui-catalog-doctor probe --url "http://127.0.0.1:8188/object_info" --timeout 30 --output live-probe.json --html live-probe.html
```

请求/读取响应耗时与本地 JSON 分析耗时分别统计。报告会隐藏 URL 主机和路径。只有显式执行该命令才会访问接口。

### 只读测试现有输入目录

```powershell
comfyui-catalog-doctor bench-dir --path "C:\ComfyUI\input" --rounds 40 --warmup-rounds 3 --output input-benchmark.json --html input-benchmark.html
```

只扫描目录第一层，不递归，贴近 ComfyUI 输入下拉列表的扁平枚举行为。不会创建、修改或删除目录中的文件。每个预热轮次都会执行三种操作，但不计入正式样本；正式测量时会轮换三种操作的起始顺序，降低固定顺序造成的偏差。缓存状态仍由操作系统控制，工具不会清空缓存。Linux 通过挂载信息识别文件系统类型（例如 `btrfs`、`cifs`、`nfs`）；Windows 通过卷信息识别文件系统，并区分网络驱动器和本地卷。报告不会包含挂载点、服务器名称、卷标或挂载源。macOS 文件系统识别尚未实现。p95 至少需要 40 个样本，p99 至少需要 200 个样本才显示，这只是显示门槛，不代表统计置信区间。

### 生成扁平合成目录

```powershell
comfyui-catalog-doctor synth --path ".\comfyui-input-5408" --files 5408 --dirs 0
```

然后执行测试和清理：

```powershell
comfyui-catalog-doctor bench-dir --path ".\comfyui-input-5408" --rounds 40 --warmup-rounds 3
comfyui-catalog-doctor clean-synth --path ".\comfyui-input-5408" --confirm
```

合成文件是零字节 `.png` 占位文件，不是真正的图片，不能放进工作流使用。`synth` 不会覆盖已有目录。清理命令必须找到本工具写入的精确所有权标记，并且必须提供 `--confirm`。

### 比较升级前后的节点目录（v0.4.0）

```sh
comfyui-catalog-doctor compare --before old.json --after new.json --top 100 --html changes.html
```

比较完整目录的新增、删除和修改，包括大小未变化的内容修改；汇总不受展示行数限制。报告不输出原始选项值或文件路径，但节点名称仍可能敏感。

### 检查工作流节点覆盖（v0.5.0）

```sh
comfyui-catalog-doctor check-workflow --catalog object_info.json --workflow workflow.json --html coverage.html
```

支持 UI 工作流和 API prompt 格式，统计目标目录中未列出的节点类型。不输出提示词、文件路径或控件值。前端专用节点可能正常缺席，子图不展开；这不是执行校验或插件安装器。

## 报告隐私

- 现有目录扫描只读。
- JSON/HTML 报告不包含绝对目录路径。
- 探测报告隐藏接口主机和路径。
- 不会自动上传报告。
- 报告仍可能包含所分析 ComfyUI 目录中的节点名称和选项数量，公开分享前应先检查。
- 接口响应体超过 256 MiB 时会拒绝继续读取。

## 当前限制

- 目录基准测试目前只扫描第一层，不递归。
- 测试结果受操作系统缓存状态、存储介质、挂载选项、杀毒软件和并发 I/O 影响。预热只是尽力稳定缓存；当前没有冷缓存测试。
- 当前版本比较枚举和元数据 API，不宣称某一种 API 在所有环境都更快。
- 已记录 NAS 本地 Btrfs 与 Windows NTFS 基线，并测试了真实 Windows ComfyUI 输入目录；SMB/NFS 挂载仍未测试。
- 实时探测目前要求接口无需额外认证请求头即可访问。
- 节点大小是按序列化 JSON 和可识别选项数组估算，不等于前端实际内存占用。
- `check-workflow` 只检查节点类型是否存在，不检查连线、必填输入、控件槽位、下拉选项、模型文件或嵌套子图。

## 测试记录

v0.5.0/v0.6.0 开发版 CI、Windows NTFS 与 NAS Btrfs 测试数据及其限制见 [docs/TEST_RESULTS.md](docs/TEST_RESULTS.md)。本地文件系统数据不能代表 SMB/NFS 性能。

## 开发与路线图

- [CHANGELOG.md](CHANGELOG.md)：版本历史。
- [docs/ROADMAP.md](docs/ROADMAP.md)：同类项目对照、项目边界和分阶段路线图。
- [docs/RESEARCH_NOTES.md](docs/RESEARCH_NOTES.md)：最初的问题研究。
- [CONTRIBUTING.md](CONTRIBUTING.md)：贡献指南。

## 许可证

MIT，见 [LICENSE](LICENSE)。
