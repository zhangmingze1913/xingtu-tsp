# safe-anything 安全审查与修复

> 工具：https://github.com/erkamyaman/safe-anything
> 版本：1.2.0（a3a6ae3）
> 扫描：safe-anything xingtu-tsp --offline --json
> 日期：2026-11-30

## 1. 初始结果

`	ext
files_scanned  329
findings       50
exit           1
`

按规则：

| 规则 | 数量 | 级别 |
| --- | ---: | --- |
| code.xss-inner-html | 23 | medium |
| secret.hardcoded-password | 19 | high |
| mobile.insecure-storage | 4 | medium |
| secret.url-credentials | 3 | high |
| secret.private-key | 1 | critical |

## 2. 修复

### 2.1 硬编码凭据

`	ext
文档示例：admin123/taosdata/开发密码 -> 环境变量占位
脚本默认参数：改为读取 TSP_ADMIN_PASSWORD / TSP_TDENGINE_PASSWORD
docker-compose：数据库 URL/JWT secret 必须由环境注入
k8s ConfigMap：移除 TDengine 密码
k8s secret.example：改为 Secret 模板占位并标注扫描理由
`

### 2.2 前端 token 存储

`	ext
localStorage -> 不持久化 access/refresh token
token 仅保存在页面内存，刷新页面需重新登录
sessionStorage 只保留非敏感 user 展示信息
`

### 2.3 XSS

新增：

`	ext
sanitizeHtml(): DOMParser + 移除 script/iframe/object/embed/link/meta/base/style
                  移除 on* / srcdoc
                  拒绝 javascript: 与 data:text/html URL
setSafeHtml(): sanitizeHtml + replaceChildren
`

所有 25 处 innerHTML 赋值改为 setSafeHtml。

新增 CSP：

`	ext
default-src 'self'
script-src 'self'
style-src 'self' 'unsafe-inline'
img-src 'self' data: https:
connect-src 'self' ws: wss:
object-src 'none'
base-uri 'self'
frame-ancestors 'none'
`

### 2.4 测试私钥

	ests/fixtures/tls/server-key.pem 是本地 mTLS 测试夹具，不是生产凭据。
加入 .safe-anything-ignore 并在文件头说明理由。

## 3. 修复后

`	ext
files_scanned  329
findings       0
exit           0
`

验证：

`	ext
node --check web/app.js  -> ok
Rust lib                 -> 334 passed
`

## 4. 残余风险

`	ext
safe-anything 是模式扫描，不追踪数据流，也不证明“无漏洞”
sanitizeHtml 是允许式清洗的补充，不是完整 HTML sanitizer
模板仍应优先 escapeHtml 输出不可信值
CSP 依赖浏览器支持；服务端仍应设置响应头
未做依赖漏洞检查（--offline）
`

后续：

`	ext
在线运行一次依赖检查（OSV）
用浏览器 E2E 验证登录/仪表盘/弹窗/地图
服务端增加 CSP/HSTS/X-Content-Type-Options 响应头
`
