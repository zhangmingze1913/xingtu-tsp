# 1.0.0 发布说明

> 日期：2026-12-13
> 定位：自托管 TSP 1.0（内部规划功能闭环）
> 不等同于华为 VDAS 对等产品，也不构成 50k/1M 容量或合规认证声明。

## 1. 范围

```text
车辆/终端/遥测/告警/围栏/轨迹
车辆激活、车主绑定/转让、驾驶员
数字钥匙：权限、TTL、撤销、nonce、续期、轮换
设备影子 desired/reported
OTA：单车 + 批次（导出/审批/暂停/恢复/取消/重试/回滚/灰度）
运营分析
IAM 用户/吊销/组织上下文
MQTT JSON 桥、JT808/JT809/GB32960 既有接入
HttpOnly Cookie + CSRF + CSP
```

## 2. 版本与迁移

```text
Cargo / OpenAPI / K8s image tag: 1.0.0
迁移：0001..0040
从 0.4.x 升级：启动自动补 0040（OTA 审批字段）
```

## 3. 验证

```text
lib                    347 passed
其余集成/二进制       85 passed
Playwright              9 passed
fmt / clippy           clean
```

CI 以 GitHub Actions 的 test + e2e 结果为准；发布提交后单独确认。

## 4. 性能快照

环境：

```text
Windows 10
release 1.0.0 构建（lto=thin, codegen-units=16）
SQLite
demo 数据 18 台车
单机
```

结果：

```text
车辆列表 冷启动首轮 n=100
  avg 12.1 ms, p50 9.0 ms, p95 29.0 ms
  10×10 并发 396.2 req/s

车辆列表 预热后 n=100
  avg 5.2 ms, p50 4.4 ms, p95 8.9 ms, max 19.4 ms
  10×10 并发 647.2 req/s，0 失败

dashboard            p50 1.5 ms / p95 4.2 ms
alerts (50)          p50 2.4 ms / p95 5.3 ms
vehicles (50/page)   p50 3.9 ms / p95 22.5 ms
```

边界：

```text
18 车、单机、SQLite
不是 50k/100k/1M 容量证明
PostgreSQL/MySQL/Kingbase 未在本次重新压测
```

## 5. 安全复核

```text
HttpOnly access/refresh Cookie
双提交 CSRF（tsp_csrf + X-CSRF-Token）
CSP 自动 SHA-256（播放器内联脚本）
nosniff / SAMEORIGIN / no-referrer / Permissions-Policy
production HSTS
登录失败与激活失败限流
数字钥匙 nonce 防重放 + 轮换撤销旧 key
生产启动拒绝默认 admin123
```

未完成：

```text
cargo audit：RustSec advisory 数据库网络拉取失败，未取得报告
release-preflight.ps1：需要本地 PostgreSQL/Redis，未运行
```

## 6. 1.0 不包含（外部依赖）

```text
HJ1239 规范/真实设备
50k/100k/1M 多源多节点
湖仓/实时入湖
移动端/视频 AI/V2X
等保/部标认证
华为租户控制台逐页对照
```

## 7. 升级/回滚提示

```text
升级前备份数据库
先跑 migration Job（或启动一次完成 0040）
浏览器用户需重新登录以获取 Cookie
回滚镜像前确认 0040 列可兼容旧版本（旧版本忽略该列）
```
