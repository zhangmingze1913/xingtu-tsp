# 认证 Cookie 与前端凭证存储

> 日期：2026-12-13
> 目标：不再把 access/refresh token 持久化到 localStorage。

## Cookie

登录/刷新成功设置：

```text
tsp_access    HttpOnly; Path=/;          SameSite=Strict; Secure(production)
tsp_refresh   HttpOnly; Path=/api/auth;  SameSite=Strict; Secure(production)
tsp_csrf      Path=/; SameSite=Strict; Secure(production)  # 非 HttpOnly，供 JS 读取
```

- access TTL 与 JWT access TTL 一致
- refresh TTL 与 refresh token 一致
- 登出同时清除两个 Cookie

## 鉴权路径

```text
Authorization: Bearer <token>   保留，兼容 API 客户端
tsp_access Cookie              浏览器页面/WS/媒体 iframe
tsp_refresh Cookie             仅 /api/auth/refresh
```

## 前端

```text
登录：服务端 Set-Cookie；JS 不保存 token
API：fetch credentials: same-origin，不设置 Authorization
WS：无 token 时直接连接，服务端从 Cookie 鉴权
刷新页面：无 token，但有非敏感 user 标记 -> POST /auth/refresh -> 新 Cookie
登出：POST /auth/logout，服务端清 Cookie
localStorage：只保留 user 展示信息，不含 token
```

## 测试

```text
tests/auth.rs
  Set-Cookie 含 HttpOnly/SameSite=Strict
  仅有 tsp_refresh Cookie 时 /auth/refresh 成功
Playwright 7/7
  刷新页面仍保持登录
  媒体 iframe / WebSocket 正常工作
```

## CSRF

```text
写请求（POST/PUT/PATCH/DELETE）使用 Cookie 鉴权时：
  X-CSRF-Token 必须等于 tsp_csrf Cookie
Bearer/API key 请求不受影响
登录端点免校验
刷新/登出同样受保护
```

测试：

```text
Cookie-only POST 无 CSRF -> 403
同时带 tsp_csrf Cookie 与头 -> 201
```

## 限制

```text
同源 XSS 仍可发起已登录请求（但读不到 HttpOnly token）
API 客户端仍从登录 JSON 获取 token
```
