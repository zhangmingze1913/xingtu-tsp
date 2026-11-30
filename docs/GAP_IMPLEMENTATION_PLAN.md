# TSP 差距补齐实施规划

> 基线：`91cd79c`（2026-11-29）
> 依据：`INDUSTRY_TSP_COMPARISON.md`
> 约束：xingtu-tsp 当前定位是 TSP 参考实现/私有化底座，不是已认证商业成品。
> 原则：每个阶段必须有自动化测试和可复现验收；外部认证/硬件/分布式环境不写成“已完成”。

## 1. 目标与非目标

### 目标

```text
P0 协议：把 JT/T 808 从“核心子集”推进到“可对接主流终端”
P1 交换：JT/T 809 业务消息可双向联调
P2 新能源：GB/T 32960 登录/实时/登出/心跳闭环
P3 平台化：多租户/白标/API key/Webhook
P4 规模：10k 稳定 → 50k/100k 分布式验证
```

### 非目标（本轮不做）

```text
JT/T 1078 视频 AI/ADAS/DSM 产品化
移动端 App
全球地图/地理编码
ISO27001/SOC2/部标认证本身
1M 连接的单机承诺
```

这些需要外部硬件、认证机构、地图/视频供应商或分布式压测环境，不能靠单仓库代码完成。

## 2. 差距到阶段的映射

| 对比差距 | 阶段 | 交付 |
| --- | --- | --- |
| JT808 全量字段/报警/参数 | Phase 1 | 消息矩阵、解析、状态语义、负向测试 |
| JT809 业务消息 | Phase 2 | 登录/注销/心跳/定位/报警/平台 ACK |
| GB32960 全量 | Phase 3 | 0x01/0x02/0x04/0x07/平台应答 |
| 多租户/白标/集成 | Phase 4 | 租户、reseller、API key、Webhook |
| 50k/1M | Phase 5 | 分布式压测报告/SLO |
| 视频 AI/移动端/生态 | 外部 | 采购/合作/认证，不在代码规划内 |

## 3. Phase 0：基线与一致性测试台（1 周）

### 交付

```text
standards/conformance matrix 更新
golden frame 样本库（正常/边界/非法/重复/分包）
CI job：codec roundtrip + fuzz corpus + gateway smoke
测试报告模板
```

### 验收

```text
所有声明支持的消息都有正/反用例
CI 可重复执行
不用“常量存在”代表“已实现”
```

## 4. Phase 1：JT/T 808-2019 P0（2–3 周）

### 1.1 位置/报警语义

```text
0x0200 状态位：ACC/定位/南北纬/东西经/停驶/定位方式
0x0200 报警位：紧急/超速/疲劳/危险/GNSS 故障等
0x0200 常用 TLV：里程/油量/胎压/温度/IO/模拟量/信号/卫星
```

验收：

```text
位定义单测
报警与状态 extra_json 快照
非法 TLV 严格拒绝
```

### 1.2 注册/鉴权/参数

```text
0x0100 legacy 37 / 2019 76 双布局
0x0107 属性字段宽度
0x8103/0x8106 参数版本/差异/重试
0x0200 流水号回绕
```

### 1.3 连接可靠性

```text
0x0704 分包/乱序/超时/限流
重复包幂等（telemetry_claims）
跨节点 session kick
```

### 验收 DoD

```text
P0 消息 100% 有正/反用例
至少 2 类终端/模拟器互通
异常/重传/并发测试通过
```

## 5. Phase 2：JT/T 809-2019（3–4 周）

```text
登录/注销/心跳/平台 ACK
车辆定位/报警转发
上下级平台握手/平台编码映射
CRC/长度/流水号校验
断线重连/重发/去重/顺序
监管平台联调
```

验收：

```text
809 必选消息互通
断网/重连/重复包测试通过
监管平台联调报告
```

## 6. Phase 3：GB/T 32960.3-2025（2–3 周）

```text
0x01 全数据单元：整车/电机/电池/发动机/极值/报警
0x02 实时/补发
0x04 登出、0x07 心跳
平台应答/命令
VIN/ICCID/时间/加密校验
2025 一致性和地方差异
```

验收：

```text
0x01–0x07 必选字段全覆盖
2 家新能源终端/平台互通
数据对账
```

## 7. Phase 4：多租户/白标/集成（3–4 周）

```text
tenant/reseller 模型
租户级配置/品牌/配额
API key/Webhook/SDK
组织层级/权限
计费/账单边界
```

验收：

```text
跨租户隔离测试
API key 轮换/吊销
Webhook 重试/签名
```

## 8. Phase 5：规模与高可用（4–6 周）

```text
50k/100k 分布式压测
多源 IP/多压测机
网关分片/一致性路由
PostgreSQL/Redis 分片
多区域/容灾/SLA
```

验收：

```text
50k 稳定 30–60 分钟，错误率 < 0.1%
100k 压测报告
1M 仅在分布式环境验证后声明
```

外部依赖：

```text
多台压测机/多源 IP
Kiri/K8s 多节点
独立 DB/Redis 集群
25GbE 网络
```

## 9. Phase 6：外部能力（不纳入代码完成）

```text
JT/T 1078/GB28181 视频
ADAS/DSM/视频 AI
移动端 App
全球地图/地理编码
部标/等保/ISO 认证
硬件型号库/前装协议
```

这些需要采购、合作或认证，不以“仓库有代码”冒充完成。

## 10. 执行顺序与门禁

```text
Phase 0 通过 → Phase 1
Phase 1 DoD → Phase 2/3 并行
Phase 2/3 DoD → Phase 4
Phase 4 DoD → Phase 5
Phase 5 需要外部环境
```

每个 PR 必须：

```text
cargo fmt --check
cargo clippy --all-targets -D warnings
cargo test --all-targets
更新 standards matrix
更新测试报告
```

## 11. 本轮立即执行（Sprint 1）

选择 Phase 1.1 的最小可交付：

```text
0x0200 状态位/报警位语义化
extra_json 增加 status_bits / alarm_bits
正/反单元测试
```

理由：

```text
不依赖新协议文档采购
不影响现有入库
直接提升终端报警/状态可解释性
可快速自动化验收
```

## 12. 完成定义

整个规划“完成”必须同时满足：

```text
Phase 0–4 DoD 全部通过
Phase 5 有可复现报告（或明确外部阻塞）
外部能力有采购/认证结论
所有变更已提交/推送
```

仅代码通过、未认证/未分布式压测，只能称“实现完成”，不能称“商业合规完成”。

## 13. 风险

```text
JT/T 809/32960 全文/测试用例需授权采购
真实终端样本不足
Kiri 单机 4vCPU/10GB 无法验证 50k/1M
合规认证周期长
视频/地图/硬件生态需合作
```

每个风险在对应阶段开始前确认，不以假设推进。


## 14. 执行记录

### Round 1（2026-11-29）

```text
0x0200 status_bits/alarm_bits
location_decodes_status_and_alarm_bits
```

### Round 2

```text
0x0100 legacy/2019 tests
0x0107 80-byte boundary + GNSS fix
standards-matrix 0x0104/0x0107/0x0200 updated
```

### Round 3

```text
0x0704 data_type 0/1 validation
location_batch_rejects_unknown_type_and_bounds
lib baseline 306
```


### Round 4

```text
0x0104 duplicate response version dedup
duplicate_parameter_response_does_not_bump_version
lib baseline 307
```


### Round 5

```text
FragmentAssembler extracted
out-of-order/duplicate/TTL/bad metadata tests
spool test lock made cross-module
lib baseline 309
```


### Round 6

```text
u16 serial wrap skips 0 (65535 -> 1)
serial_wraps_from_max_to_one_not_zero
lib baseline 310
```


### Round 7

```text
0x8106 pending query IDs
0x0104 clears pending query
maintenance auto-retries 0x8106 after timeout
lib baseline 311
```


### Round 8

```text
build_subpackage_frame
subpackage parser/assembler unit test
fragmented location body reassembly test
network-level fragment test removed (unstable)
lib baseline 313
```


### Round 9

```text
TCP out-of-order subpackage location test
JT808 integration tests serialized to avoid global session races
lib 313 / integration 51
```


### Round 10

```text
JT809 minimal main-link gateway
login/logout/linktest responses
real Jt809Connection login test
lib baseline 314
```


### Round 11

```text
JT809 0x1200/0x1300/0x1400 envelope parse
0x9001 platform ACK
extended real TCP gateway test
```


### Round 12

```text
GB/T 32960 0x04 logout -> mark vehicle offline + close
0x07 heartbeat accepted without ingest
DB offline + gateway duplex tests
lib baseline 316
```


### Round 13

```text
GB32960 opt-in platform ACK (TSP_GB32960_PLATFORM_ACK)
heartbeat ack test
lib baseline 317
```


### Round 14

```text
Phase 4 start: /api/branding
TSP_BRAND_NAME/LOGO/PRIMARY_COLOR
public branding integration test
lib 317 / integration 52
```


### Round 15

```text
org_branding table / DB upsert
GET /api/branding?org=
PUT /api/branding/{org} admin-only
validation + 3 integration tests
lib 318 / integration 54
```


### Round 16

```text
TSP_API_KEYS static service accounts
X-API-Key extractor
API key integration test
lib 318 / integration 55
```


### Round 17

```text
api_keys table + create/list/revoke
DB key auth with last_used
create/use/revoke integration test
lib 319 / integration 56
```


### Round 18

```text
API key rotation
old key invalid / new key valid test
lib 319 / integration 57
```


### Round 19

```text
frontend consumes /api/branding
title/login/sidebar/breadcrumb/color/favicon
no test-count change
```


### Round 20

```text
webhooks table + create/list/delete
HMAC-SHA256 test delivery + 3 retries
integration test
lib 319 / integration 58
```


### Round 21

```text
Alert EventBus -> webhook dispatcher
shared signed/retry delivery service
alert delivery integration test
lib 319 / integration 59
```


### Round 22

```text
webhook alert org filtering (org + global)
webhook_org_filter_keeps_global_hooks
lib 320 / integration 59
```


### Round 23

```text
webhook SSRF guard (loopback/private/link-local)
TSP_WEBHOOK_ALLOW_PRIVATE escape hatch
lib 321 / integration 59
```


### Round 24

```text
webhook_deliveries persistence
GET /api/webhooks/{id}/deliveries
failed delivery dead-letter record test
lib 322 / integration 59
```


### Round 25

```text
failed webhook delivery replay
only failed status allowed
new delivery record
lib 322 / integration 60
```


### Round 26

```text
webhook X-TSP-Timestamp
signature covers timestamp.body
receiver-side HMAC verification test
lib 322 / integration 60
```


### Round 27

```text
webhook delivery-time DNS re-resolve and IP pinning
private target rejection test
lib 323 / integration 60
```


### Round 28

```text
automatic dead-letter retry (60s, once)
next_attempt_at/replayed_at
due/mark DB test
lib 324 / integration 60
```


### Round 29

```text
per-org API key quota
per-org webhook quota
409 on exceeded
lib 324 / integration 61
```


### Round 30

```text
Phase 5 environment audit: Kiri 2 vCPU / 10 GiB
20k single-node evidence recorded
50k/100k/1M marked external distributed environment
docs/SCALE_TEST_REPORT.md
```


### Round 31

```text
JT809 upstream envelope persistence
serve_with_db / serve_listener_with_db
inbound DB + gateway test
lib 326 / integration 61
```


### Round 32

```text
jt808_load TSP_LOAD_START_INDEX
disjoint terminal ranges for multi-generator runs
```


### Round 33

```text
api_key_usage per key/day
auth success accounting
admin usage endpoint
lib 327 / integration 61
```


### Round 34

```text
daily API key request quota
429 on exceeded
lib 327 / integration 62
```


### Round 35

```text
org/day API usage aggregation
TSP_BILLING_RATE_PER_1K_REQUESTS estimate
lib 327 / integration 62
```


### Round 36

```text
resellers parent/child mapping
admin assign/list
lib 328 / integration 63
```


### Round 37

```text
reseller hierarchy cycle detection
400 on cycle
lib 328 / integration 63
```


### Round 38

```text
reseller child usage rollup
estimated reseller cost
lib 328 / integration 63
```


### Round 39

```text
reseller mapping delete
404 on missing
lib 328 / integration 64
```


### Round 40

```text
API key create audit
reseller assign audit
audit query integration test
lib 328 / integration 64
```


### Round 41

```text
api_key rotate/revoke audit
webhook create/delete audit
reseller remove audit
audit assertions
lib 328 / integration 64
```


### Round 42

```text
docs/IMPLEMENTATION_AUDIT.md
Phase 0-5 status against DoD
external capability list
no test-count change
```


### Round 43

```text
webhook.test / webhook.replay audit
audit assertions in webhook tests
lib 328 / integration 64
```


### Round 44

```text
org integration-config purge
admin DELETE /api/orgs/{org}
audit org.purge
lib 329 / integration 65
```


### Round 45

```text
implementation audit refreshed
329 lib / 65 integration
org integration purge
```
