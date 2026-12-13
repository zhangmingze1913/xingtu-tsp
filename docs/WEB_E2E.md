# 浏览器 E2E 冒烟

> 日期：2026-12-13
> 工具：Playwright 1.49.0 + Chromium 131 headless
> 环境：隔离 SQLite，18082/19092，admin/admin123

## 覆盖

```text
登录
运营总览
车辆管理 -> 新增车辆 -> 车辆档案
实时监控 -> 地图 canvas/车辆切换
媒体播放 -> /media iframe
告警中心 -> 确认告警
指令中心 -> 下发指令（确认弹窗）
平台管理 -> 用户管理 -> 新建 -> 重置密码 -> 删除
WebSocket 握手
```

结果：

```text
E2E OK
无 pageerror
无 console error
```

## 启动

```powershell
$env:TSP_BIND='127.0.0.1:18082'
$env:TSP_JT808_ADDR='127.0.0.1:19092'
$env:TSP_JT808_ALLOW_PLAINTEXT='true'
$env:TSP_DATABASE="$PWD/data/e2e.db"
$env:TSP_DEMO_MODE='false'
$env:TSP_ENV='development'
$env:TSP_ADMIN_PASSWORD='admin123'
.\target\debug\xingtu-tsp.exe
```

仓库内套件：

```bash
cd e2e
npm ci
npx playwright install chromium
npm test
```

覆盖：

```text
IAM 新建/重置/删除
车辆新增/详情（OTA 批次创建/详情
数字钥匙创建/展示
影子编辑/OTA 创建与回执/车主区块）
告警确认/远控下发
实时地图/媒体 iframe
移动端 390x844 侧栏/IAM
车主转让（UI 完整流程）
```


## 已发现并修复

```text
1. 登录路径绕过 enterApp，管理员看不到 IAM
   -> applyUser 统一控制显隐
2. WebSocket bearer 子协议未回选
   -> 升级响应增加 Sec-WebSocket-Protocol
```

## 限制

```text
套件已入库并纳入 CI（`.github/workflows/ci.yml` e2e job）
仅一个移动端视口，未做视觉回归
未做移动端
未做视觉回归
```
