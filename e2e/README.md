# xingtu-tsp Playwright E2E

## 安装

```bash
cd e2e
npm ci
npx playwright install chromium
```

## 启动干净服务

```powershell
$env:TSP_BIND='127.0.0.1:18082'
$env:TSP_JT808_ADDR='127.0.0.1:19092'
$env:TSP_JT808_ALLOW_PLAINTEXT='true'
$env:TSP_DATABASE="$PWD/data/e2e-suite.db"
$env:TSP_DEMO_MODE='false'
$env:TSP_ENV='development'
$env:TSP_ADMIN_PASSWORD='admin123'
$env:TSP_COMMAND_MODE='simulated'
.\target\debug\xingtu-tsp.exe
```

## 运行

```bash
cd e2e
npm test
```

可覆盖地址：

```bash
E2E_BASE_URL=http://127.0.0.1:18082 npm test
```

## 覆盖

```text
IAM 新建/重置密码/删除
车辆新增/详情（含车主区块）
超速告警确认
远控指令下发（确认弹窗）
实时地图 canvas/车辆切换
媒体页 iframe
移动端 390x844 侧栏/IAM
OTA 批次创建/详情
车主转让（UI 完整流程）
```

## 约束

```text
需要干净数据库或唯一数据；测试本身使用时间后缀
告警有去重窗口，测试每次创建新车辆
命令模式必须为 simulated 或 jt808
CI 尚未接入；本地/发布前执行
```
