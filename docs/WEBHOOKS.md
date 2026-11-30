# Webhook（Phase 4 起点）

## 管理

```http
POST   /api/webhooks
GET    /api/webhooks
DELETE /api/webhooks/{id}
POST   /api/webhooks/{id}/test
```

创建：

```json
{"url":"https://example.com/hook","secret":"${TSP_WEBHOOK_SECRET}"}
```

返回 secret 仅一次；未提供则生成 `whsec_...`。

## 投递

测试投递：

```text
X-TSP-Event: webhook.test
X-TSP-Timestamp: <unix-seconds>
X-TSP-Signature: sha256=<HMAC-SHA256(timestamp + "." + body, secret)>
```

重试：

```text
最多 3 次
退避 0 / 200ms / 500ms
返回 attempts/status/delivered/error
```

## 边界

```text
Alert 事件自动投递（EventBus 订阅）
手动 test 投递
未自动订阅 Telemetry/Command 事件
delivery 记录持久化（delivered/failed/attempts/error）
GET /api/webhooks/{id}/deliveries 查询最近 50 条
后台每 60s 自动重放一次失败投递（最多一次，标记 replayed_at）
手动 replay 仍可用
按车辆 org 过滤：同 org + 全局（空 org）订阅
车辆 org 未知时只投全局订阅
SSRF 防护：拒绝 loopback/私网/链路本地/未指定/组播
测试/内网部署可设 TSP_WEBHOOK_ALLOW_PRIVATE=1
租户过滤尚不完整
```

下一阶段：

```text
事件总线订阅 + 持久化 delivery
死信/重放/签名时间戳
域名白名单/出站代理
租户级 webhook
```


## 死信重放

```http
POST /api/webhooks/{id}/deliveries/{delivery_id}/replay
Authorization: Bearer <admin>
```

仅 `status=failed` 可重放；成功投递返回 400。

重放复用原 event/payload，生成新的 delivery 记录。


## 配额

```text
TSP_MAX_WEBHOOKS_PER_ORG=100
```

按 org 统计订阅；超限创建返回 409。
