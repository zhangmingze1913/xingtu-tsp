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
{"url":"https://example.com/hook","secret":"optional"}
```

返回 secret 仅一次；未提供则生成 `whsec_...`。

## 投递

测试投递：

```text
X-TSP-Event: webhook.test
X-TSP-Signature: sha256=<HMAC-SHA256(body, secret)>
```

重试：

```text
最多 3 次
退避 0 / 200ms / 500ms
返回 attempts/status/delivered/error
```

## 边界

```text
当前只有手动 test 投递
未自动订阅 Alert/Telemetry/Command 事件
未持久化 delivery 记录/死信
未做 SSRF 私网拦截
租户过滤尚不完整
```

下一阶段：

```text
事件总线订阅 + 持久化 delivery
死信/重放/签名时间戳
SSRF 防护/域名白名单
租户级 webhook
```
