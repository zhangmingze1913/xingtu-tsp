# 车辆激活与车主绑定（Step 1）

> 版本：0.1.0（2026-12-12）
> 对照：华为云 VDAS TSP 的“车辆激活/车主认证”能力
> 范围：车辆激活状态机与一次性激活码；不包含数字钥匙/真实车主实名认证。

## Web 控制台

```text
车辆详情 -> 车辆激活
未激活：生成一次性激活码、输入激活码
激活后显示 active，隐藏激活入口
```

## API

```http
POST /api/vehicles/{id}/activation   # 生成一次性激活码（write）
GET  /api/vehicles/{id}/activation   # 查询激活状态（read）
POST /api/vehicles/{id}/activate     # 使用激活码激活（write）
GET  /api/vehicles/{id}/owners       # 车主列表（read）
POST /api/vehicles/{id}/owners       # 绑定 owner/driver（write）
DELETE /api/vehicles/{id}/owners/{user_id} # 解绑（write）
GET  /api/vehicles/{id}/owner-candidates # 同组织未绑定用户（read）
POST /api/vehicles/{id}/owners/{user_id}/transfer # 车主转让（write）
```

激活码：

```text
TSP-XXXXXXXXXXXX
只返回一次
SHA-256 存储
24 小时过期
```

## 状态机

```text
(none) --issue--> pending --activate(correct code)--> active
pending --activate(wrong/expired)--> pending
active --activate(same code)--> active (幂等)
activate -> vehicle_owners(owner=当前用户)
active --issue--> 409
```

## 权限

```text
admin: 全部组织
operator/viewer: 仅本组织车辆
跨组织: 403
```

## 示例

```bash
curl -X POST http://127.0.0.1:8090/api/vehicles/veh_001/activation \
  -H "Authorization: Bearer $TOKEN"

# {"vehicle_id":"veh_001","status":"pending","code":"TSP-...","expires_at":"..."}

curl -X POST http://127.0.0.1:8090/api/vehicles/veh_001/activate \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"code":"TSP-..."}'
```

## 数据表

```text
vehicle_activation
  vehicle_id PK
  org_name
  status (pending|active)
  code_hash
  code_expires_at
  activated_by
  activated_at
  created_at / updated_at
```

## 测试

```text
vehicle_activation_is_one_time_and_org_scoped
activation_expiry_is_strict
activation_state_moves_pending_to_active
```

覆盖：

```text
生成/查询
错误码拒绝
正确码激活
同码幂等
激活后再生成 409
跨组织 403
过期/非法时间拒绝
```

## 限制

```text
车主绑定表已实现（激活用户自动成为 owner）
未实现车主实名/多车主管理 API
未实现数字钥匙/SE/TEE
未实现短信/邮件激活码投递
未实现激活码尝试次数限流/锁定
未实现 suspended/revoked 状态
```

下一阶段：

```text
Step 2 数字钥匙/远控授权
Step 3 MQTT/HJ1239 接入
```
