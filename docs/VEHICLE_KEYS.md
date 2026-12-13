# 数字钥匙与远控授权（Step 2）

> 版本：0.1.0（2026-12-12）
> 对照：华为云 VDAS TSP 的“数字钥匙/远程控制”
> 范围：软件级数字钥匙、权限、有效期、撤销与远控鉴权；不包含 SE/TEE/手机安全载体。

## Web 控制台

```text
车辆详情 -> 数字钥匙
创建 owner/driver/guest
明文只显示一次
列表状态/权限/有效期
撤销
```

## API

```http
POST   /api/vehicles/{id}/keys                 创建钥匙（write）
GET    /api/vehicles/{id}/keys                 列表（read）
DELETE /api/vehicles/{id}/keys/{key_id}        撤销（write）
POST   /api/vehicles/{id}/keys/{key_id}/renew  续期（write）
POST   /api/vehicles/{id}/keys/{key_id}/rotate 轮换（write）
POST   /api/vehicles/{id}/key-commands         使用钥匙下发远控（无 JWT）
```

创建：

```json
{
  "subject_type": "driver",
  "subject_name": "Alice",
  "permissions": ["lock", "unlock"],
  "ttl_hours": 2
}
```

返回一次性明文：

```json
{
  "id": "...",
  "key": "VK-...",
  "permissions": ["lock", "unlock"],
  "valid_from": "...",
  "valid_until": "..."
}
```

钥匙命令：

```http
POST /api/vehicles/{id}/key-commands
X-Vehicle-Key: VK-...
X-Vehicle-Nonce: <8..128 chars, one-time>
Content-Type: application/json

{"command":"lock"}
```

## 权限

支持命令：

```text
lock unlock start stop ac_on ac_off
flash honk find charge_start charge_stop window_close
```

默认：

```text
owner  -> 全部
driver -> lock/unlock/start/stop/ac_on/ac_off
guest  -> unlock
```

## 校验

```text
SHA-256 存储，明文只返回一次
绑定 vehicle_id
有效期 valid_from..valid_until
撤销 revoked_at
命令必须在 permissions 内
nonce 必填，同一 key+nonce 只能使用一次
command_mode=disabled -> 409
```

错误：

```text
401 无效/过期/撤销的钥匙
403 权限不足
404 车辆/钥匙不存在
409 远控通道禁用
```

## 数据表

```text
vehicle_keys
  id PK
  vehicle_id
  org_name
  subject_type (owner|driver|guest)
  subject_name
  permissions (comma separated)
  key_hash (unique)
  valid_from / valid_until
  revoked_at
  created_by / created_at
```

## 测试

```text
digital_key_authorizes_only_granted_commands
key_permissions_and_time_are_strict
key_is_bound_to_vehicle_and_revocable
```

覆盖：

```text
创建/列表（不回传 key）
允许命令 202
越权命令 403
撤销后 401
非法 key 401
权限/时间/撤销判定
```

## 限制

```text
未接 SE/TEE/手机安全载体
未实现钥匙轮换/续期
未实现命令级 nonce/防重放
未实现按钥匙限流
未实现车主账号/实名
```

下一阶段：

```text
Step 3 MQTT/HJ1239 接入
Step 4 OTA/设备影子
```


## 续期与轮换

```text
renew: 只延长未撤销且未过期 key 的 valid_until
       总生命周期从 valid_from 起最多 8760 小时
rotate: 新 key 同 subject/permissions，旧 key 同事务撤销
        新明文只返回一次
```

测试：

```text
续期后 valid_until 增大
轮换后旧 key 401，新 key 可下发命令
列表包含 1 个 revoked
```
