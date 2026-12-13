# IAM 用户管理（Step 7）

> 版本：0.1.0（2026-12-12）
> 对照：华为云控制台 IAM/租户用户管理
> 范围：用户列表/创建/角色组织更新/删除；不含 Web 管理页与 IAM 策略继承。

## Web 控制台

```text
侧栏“平台管理 -> 用户管理”
仅 admin 可见
列表/新建/重置密码/删除
```

## API

```http
GET    /api/users              admin
POST   /api/users              admin
PATCH  /api/users/{id}         admin
PUT    /api/users/{id}/password admin 重置密码
DELETE /api/users/{id}         admin
```

创建：

```json
{
  "username": "ops",
  "password": "ops12345",
  "display_name": "Ops",
  "role": "viewer",
  "org_name": "Org-A"
}
```

## 校验

```text
username 3..=64 ASCII 字母数字/._-
password 8..=128
display_name 1..=128
org_name 1..=128
role admin|operator|viewer
重复 username -> 409
```

## 保护

```text
不能删除当前登录用户
不能删除最后一个 admin
不能把最后一个 admin 降级
```

## 审计

```text
iam.user.create
iam.user.update
iam.user.delete
```

## 测试

双节点 E2E（2026-12-13，共享 PostgreSQL + Redis + JWT key）：

```text
A 登录 clusteruser 签发 token -> GET /api/vehicles 200
B PATCH /api/users/{id}
A 同一 token GET /api/vehicles -> 401
Redis tsp:revoked-user:<id> 写入 cutoff
```

```text
admin_can_manage_iam_users
admin_cannot_delete_self
```

浏览器 E2E（Playwright Chromium，2026-12-13）：

```text
登录 admin
侧栏 用户管理
新建 e2eops
重置密码
删除 e2eops
无 console/page error
```

覆盖：

```text
列表/创建
重复 409
新用户登录
非 admin 403
角色/组织更新
删除后登录 401
自删 400
角色更新后旧 JWT -> 401
重置密码后旧 JWT/旧密码 401，新密码 200
```

## 限制

```text
更新/删除/重置密码会即时吊销该用户已签发 JWT + refresh token
单节点：进程内 cutoff
集群模式：Redis `tsp:revoked-user:<id>` 传播，各节点鉴权时查询
负缓存 5 秒：未吊销用户不每次打 Redis；跨节点吊销最坏 5 秒生效

管理员重置密码已实现；未实现用户自助改密/强制改密
未实现 IAM 策略/角色继承
未实现管理员组织切换
```


## 管理员组织上下文

```http
X-Org-Context: Org-B
```

规则：

```text
仅 admin 生效；非 admin 忽略
设置后车辆/告警/分析等 org_filter 限定该组织
留空恢复“全部组织”
前端把选择保存在 localStorage（非敏感）
不改 JWT/refresh，刷新页面后仍生效
```
