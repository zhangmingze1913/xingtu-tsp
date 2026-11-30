# 业界差距补齐实施规划

> 依据：`INDUSTRY_TSP_COMPARISON.md` 第 1、2、3、4、5、6 节
> 日期：2026-11-30
> 原则：可内部完成的先做；需要授权规范/真实终端/监管账号/多节点环境的，明确标为外部依赖，不虚报。

## 1. 目标

在**不伪造协议全文、不伪造压测结果**的前提下，缩小与成熟开源/闭源 TSP 的软件差距：

```text
P0 协议强校验与一致性
P0 规模与性能工程（可内部验证的部分）
P1 平台化/生态化
P2 视频 AI/移动端/地图/认证（外部）
```

## 2. 差距到工作项映射

| 对比差距 | 工作项 | 可内部完成 | 外部依赖 |
| --- | --- | --- | --- |
| JT808 全量 TLV | 已知 TLV 严格长度/边界校验；未知 TLV 保留 | 是 | 全量字段表需授权 |
| JT809 业务体 | 现有 envelope/ACK/持久化加固 | 部分 | 全文/真实平台/监管联调 |
| GB32960 全量 | 现有实时/登出/心跳/ACK 加固 | 部分 | 全文/终端/一致性用例 |
| 设备生态 | 协议兼容矩阵、型号字段 | 部分 | 真实设备/厂商资料 |
| 视频 AI/ADAS/DSM | 不纳入代码范围 | 否 | 采购/合作 |
| 多租户/白标 | 品牌、API key、Webhook、Reseller、配额、审计、组织清理 | 是 | 实际结算/支付 |
| 移动端/地图 | 不纳入代码范围 | 否 | 采购/合作 |
| 50k/100k/1M | 压测工具分片、报告 | 部分 | 多源 IP/多节点/分片 DB |
| 合规认证 | 一致性测试骨架 | 部分 | 检测机构/入网 |
| 性能工程 | 严格 TLV、熔断/限流、基准数据 | 是 | 生产容量承诺需压测 |

## 3. 执行阶段

### Phase A：协议强校验（P0）

```text
0x0200 已知固定长度 TLV 严格拒绝
0x0200 未知 TLV 保留 raw
0x0704 分片/批量边界
0x0100/0x0107 边界回归
更新 standards-matrix
```

DoD：

```text
新增非法长度用例
合法兼容用例不回归
cargo test --all-targets
```

### Phase B：平台化收口（P1）

```text
OpenAPI 3.1 描述现有 HTTP API
API key/Webhook/Reseller 管理审计（已有）
组织清理（已有）
移动端 PWA/响应式（可选）
```

DoD：

```text
API 文档与路由一致
管理接口有测试
```

### Phase C：性能工程（P0/P1）

```text
jt808_load START_INDEX 分片（已有）
增加严格 TLV 下的吞吐回归
20k 基线复测
50k 仅在外部多源环境执行
```

DoD：

```text
20k 回归数据
50k 未通过则明确外部阻塞
```

### Phase D：外部能力（P2）

```text
JT/T 1078/GB28181
ADAS/DSM/视频 AI
移动端 App
全球地图/地理编码
部标/等保/ISO 认证
```

不纳入代码完成；需要采购/合作/认证。

## 4. 每轮交付

```text
实现
单元/集成测试
cargo fmt --check
cargo clippy --all-targets -D warnings
更新 standards-matrix（如涉及协议）
自动提交/推送 GitHub
更新本文件执行记录
```

## 5. 完成定义

```text
Phase A/B/C 内部工作项全部完成
Phase D 与 50k/100k/1M 有明确外部依赖记录
不宣称未验证的全量协议/规模/认证
```

## 6. 执行记录

### Round 1

```text
0x0200 fixed-length TLV strict validation
0x01/02/03/04/06/25/30/31 wrong length -> InvalidLocation
unknown TLV raw fallback retained
fixed_length_tlvs_reject_wrong_length
lib 330 / integration 65
```


### Round 2

```text
OpenAPI 3.1 contract (docs/openapi.json)
GET /api/openapi.json
openapi_contract_is_served
lib 330 / integration 66
```


### Round 3

```text
0x0704 fragmented over real TCP (2 out-of-order subpackages)
3 batch points ingest once; total telemetry 4
matrix updated
integration 66
```


### Round 4

```text
OpenAPI path/router consistency test
all documented paths/methods return non-404
lib 330 / integration 67
```


### Round 5

```text
jt808_load TSP_LOAD_LOCATIONS / interval
0x0200 location reports after auth
default off preserves existing semantics
```


### Round 6

```text
0x11/0x12/0x13 event TLV strict lengths
overspeed/area/route semantic test
lib 331 / integration 67
```


### Round 7

```text
duplicate fragmented 0x0704 batch retransmission
telemetry stays 4 (no duplicates)
matrix updated
```


### Round 8

```text
0x0704 batch item with wrong-length TLV rejects whole batch
location_batch_rejects_invalid_tlv_item
lib 332 / integration 67
```


### Round 9

```text
0x0200 truncated 1-byte TLV header rejected
location_rejects_truncated_tlv_header
lib 333 / integration 67
```


### Round 10

```text
0x0200/0x0201 27-byte reject, 28-byte accept
encode_location_response roundtrip
lib 334 / integration 67
```


### Round 11

```text
zero-dependency Python SDK
API key/branding/webhook/reseller/usage/audit helpers
3 unittest cases with local HTTP mock
Rust baseline unchanged 334 lib / 67 integration
```


### Round 12

```text
Python SDK webhook create body test
Python SDK reseller assign body test
5 Python unittest cases
Rust baseline unchanged 334 lib / 67 integration
```


### Round 13

```text
local full-chain attempt: 0x0200 requires pre-bound terminals
jt808_load warning added; provisioning remains external
no overclaim of full-chain result
```


### Round 14

```text
internal scope closure
Phase A: known TLV/header/event/fragment/dedup + 0x0201 boundary done
Phase B: OpenAPI + router consistency + Python SDK done
Phase C: sharded load + optional 0x0200 + 20k baseline done
external: 0x0205/all TLV field table, provisioning, 50k/100k/1M
Rust 334 lib / 67 integration; Python SDK 5 tests
```


### Round 15

```text
jt808_load TSP_LOAD_PROVISION
API bind by phone fallback
create vehicle + bind + 2x 0x0200
5/5 succeeded (SQLite local)
location retry after binding propagation
```


### Round 16

```text
5/5, 50/50, 200/200 provisioning full-chain
3 location retries after first-point rejection
SQLite local evidence, not 20k/50k
```


### Round 17

```text
internal scope closure after provisioning
5/5, 50/50, 200/200 full-chain
50k/1M and external specs remain external
```
