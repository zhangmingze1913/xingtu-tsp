# API Key 服务账号（Phase 4 起点）

## 配置

```text
TSP_API_KEYS=key1:viewer:Org-A,key2:operator:Org-B
```

格式：

```text
<plain-key>:<admin|operator|viewer>:<org_name>
```

启动时只保存 SHA-256，不保存明文；日志不打印 key。

## 请求

```http
GET /api/vehicles
X-API-Key: key1
```

优先级：

```text
X-API-Key 存在 -> 匹配静态 key
否则 Authorization: Bearer <JWT>
```

## 测试

```text
api_key_authenticates_service_account
有效 key -> 200
错误 key -> 401
无凭证 -> 401
```

## 边界

```text
静态环境变量，不是数据库密钥表
无轮换/吊销 API
无 last_used/审计
无按 key 限流
```

下一阶段：

```text
api_keys 表
创建/轮换/吊销
key hash + prefix
last_used_at/审计/配额
```


## 轮换

```http
POST /api/api-keys/{id}/rotate
Authorization: Bearer <admin>
```

返回新明文 key（只此一次），旧 key 立即失效、last_used 清空。

```text
旧 key -> 401
新 key -> 200
```


## 配额

```text
TSP_MAX_API_KEYS_PER_ORG=100
```

按 org 统计未吊销 key；超限创建返回 409。


## 日用量

```http
GET /api/api-keys/{id}/usage
Authorization: Bearer <admin>
```

按 key/day 累加，鉴权成功时记账：

```json
{"items":[{"day":"2026-11-30","requests":2}]}
```

用于后续调用量配额/计费。


## 日调用配额

```text
TSP_MAX_API_REQUESTS_PER_DAY=1000000
0 = 不限制
```

超限返回 429 `rate_limited`。测试配置为 2。


## 组织级用量/估算费用

```http
GET /api/usage/org
Authorization: Bearer <admin>
```

按 org/day 汇总 API key 请求数：

```json
{"rate_per_1k_requests":0.5,"items":[{"org_name":"Org-A","day":"2026-11-30","requests":2,"estimated_cost":0.001}]}
```

费率：

```text
TSP_BILLING_RATE_PER_1K_REQUESTS=0.5
0 = 不计费
```

仅为估算边界，不是账单/结算。


## Reseller 映射

```http
POST /api/resellers   {"parent_org":"Partner","child_org":"Org-A"}
GET  /api/resellers
```

仅 admin；重复映射 409。

环检测：child 已能到达 parent 时返回 400，避免 A→B→A。

当前仅结构映射，不做分账/结算。


## Reseller 汇总用量

```http
GET /api/usage/reseller/{parent_org}
Authorization: Bearer <admin>
```

聚合所有 child org 的 API 日用量：

```json
{"parent_org":"Partner","children":["Org-A"],"total_requests":2,"estimated_cost":0.001,"items":[...]}
```

仅估算，不是结算账单。


## 删除 Reseller 映射

```http
DELETE /api/resellers/{parent_org}/{child_org}
```

成功 200；不存在 404。


## 审计

API key 创建/轮换/吊销写：

```text
action=api_key.create | api_key.rotate | api_key.revoke
target=<key id>
detail=name=...;role=...;org=...
```

Reseller 分配/删除写：

```text
action=reseller.assign | reseller.remove
target=<parent>-><child>
```

管理员可通过 `GET /api/audit?action=...` 查询。


Webhook 创建/删除写：

```text
action=webhook.create | webhook.delete | webhook.test | webhook.replay
target=<webhook id>
```


## 组织集成配置清理

```http
DELETE /api/orgs/{org}
Authorization: Bearer <admin>
```

删除：

```text
API key + usage
Webhook + deliveries
org_branding
reseller 映射（parent/child）
```

不删除：

```text
vehicles / users / telemetry / alerts
```

返回各类清理行数；写 audit `org.purge`。
