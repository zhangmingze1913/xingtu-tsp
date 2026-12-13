# 服务端安全响应头

> 日期：2026-12-13
> 范围：所有静态页面与 API 响应。

## 响应头

```text
Content-Security-Policy:
  default-src 'self'; script-src 'self' 'sha256-...'; style-src 'self' 'unsafe-inline';
  img-src 'self' data: https:; connect-src 'self' ws: wss:;
  font-src 'self' data:; object-src 'none'; base-uri 'self';
  frame-ancestors 'self'
X-Content-Type-Options: nosniff
X-Frame-Options: SAMEORIGIN
Referrer-Policy: no-referrer
Permissions-Policy: geolocation=(self), camera=(), microphone=()
Strict-Transport-Security: max-age=31536000; includeSubDomains  # production only
```

## 设计说明

```text
/media 播放器含内联脚本，启动时自动计算 SHA-256 并加入 CSP
未启用 script-src 'unsafe-inline'
/media 通过同源 iframe 嵌入，故 frame-ancestors 使用 'self'
HSTS 仅在 TSP_ENV=production 时发送
```

## 测试

```text
tests/security_headers.rs
  / 和 /api/health 均返回 CSP/nosniff/SAMEORIGIN/no-referrer/permissions-policy
Playwright 6/6
  确保 CSP 不破坏页面、WebSocket、媒体 iframe
```

## 注意

```text
播放器内联脚本变更后无需手工更新：CSP 会从 PLAYER_HTML 自动重算
前端 token 仍在 localStorage，未在本轮改动
```
