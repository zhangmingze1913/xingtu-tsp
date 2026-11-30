# TSP 实施审计（2026-11-30）

## 1. 基线

```text
lib tests          334 passed
integration tests  67 passed
fmt                clean
clippy --all-targets clean
HEAD               8bb7ff4
```

```text
Rust 1.100
Axum 0.8 / Tokio / SQLx AnyPool
SQLite / PostgreSQL / Kingbase / MySQL
```

## 2. Phase 0 — 基线

```text
[x] standards-matrix.csv
[x] golden frame 夹具
[x] codec roundtrip / 边界 / 非法帧测试
[x] CI 可重复执行
```

证据：`docs/standards-matrix.csv`、`tests/fixtures/standards/`。

## 3. Phase 1 — JT/T 808

已实现：

```text
0x0200 状态位/报警位快照
0x0100 legacy 37 / 2019 76
0x0107 边界与 GNSS 偏移修复
0x0704 data_type 校验
0x0704 builder/assembler/TCP 乱序子包
0x0104 参数版本幂等
0x8103/0x8106 超时重发
流水号 0 回绕
```

未完成：

```text
0x0205/全量 TLV 字段表（里程/油量/胎压/温度/IO/模拟量/信号等）
```

原因：

```text
需要 JT/T 808-2019 全文/授权字段表；不得凭猜测写语义
```

结论：

```text
Phase 1 DoD 未全部通过
```

## 4. Phase 2 — JT/T 809

已实现：

```text
0x5B/0x5D 帧/CRC
登录/注销/链路测试
0x9001 平台 ACK
0x1200/0x1300/0x1400 envelope 解析
envelope 持久化到 jt809_inbound_messages
真实 TCP 登录/业务测试
```

未完成：

```text
车辆/定位/报警业务体解析与转发
加密/压缩
重发/去重窗口
监管平台联调
```

## 5. Phase 3 — GB/T 32960

已实现：

```text
帧头/VIN/长度/BCC
0x02/0x03 实时/补发入库
车辆/电机/电池/极值/报警编解码
0x04 登出 -> VIN 离线
0x07 心跳
opt-in 0x02/0x03/0x07 平台 ACK
2025 版 section 编解码
```

未完成：

```text
0x05/0x06 平台登录/登出会话
0x08 时钟
加密 ACK/密钥交换完整流程
0x01 全数据单元验收
真实终端/平台互操作
2025 一致性/地方差异
```

## 6. Phase 4 — 多租户/白标/API

已实现：

```text
部署级品牌 + org_branding
GET/PUT branding，admin 编辑
前端读取 branding
API key 静态 env + DB 创建/列表/吊销/轮换
API key 数量配额 + 日请求配额（429）
API key 日用量 + org 汇总 + 估算费用
Webhook 创建/列表/删除
HMAC-SHA256 + timestamp
3 次退避重试
Alert 自动投递
org 过滤（含 global）
SSRF 创建时 + 投递时 DNS 固定
delivery 持久化/失败记录/手动重放/自动死信
Webhook 数量配额
Reseller parent/child + 环检测 + 删除 + 汇总用量
API key/reseller/webhook 管理审计
组织集成配置清理（org.purge，保留车辆/用户/遥测）
```

未完成：

```text
实际分账/结算/支付
组织软删除/恢复/属主
reseller 层级深度/审计报表
Webhook test/replay 审计
```

## 7. Phase 5 — 规模

已验证：

```text
20k 单机连接稳定
HTTP+JT808 443 req/s, p95 8.5ms
```

未通过：

```text
50k 单机（源端口/2vCPU/10GB）；provisioning 已内置，本地 200 终端全链路通过
100k
1M
```

外部依赖：

```text
多压测机/多源 IP
K8s/Kiri 多节点
PG/Redis 分片
25GbE
```

详见 `SCALE_TEST_REPORT.md`。

## 8. 外部能力（不纳入代码完成）

```text
JT/T 1078/GB28181 视频产品化
ADAS/DSM/视频 AI
移动端 App
全球地图/地理编码
部标/等保/ISO27001/SOC2 认证
硬件型号库/前装协议
监管平台联调
```

## 9. 结论

```text
可交付：协议子集、API/多租户/白标/Webhook、测试基线
不可宣称：JT808 全量、JT809/GB32960 全量、50k/100k/1M、商业合规认证
```

本仓库当前是**参考实现/私有化底座**，不是已认证商业 TSP。
