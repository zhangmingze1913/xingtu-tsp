# 华为云 IoV / VDAS 对照评估与实施规划

> 基线：xingtu-tsp `2433ed1`（2026-12-12）
> 对照：
> - 华为云智能网联 IoV：https://www.huaweicloud.com/product/iot/icv.html
> - 华为云车联网数据应用 VDAS：https://www.huaweicloud.com/solution/implementations/vdas.html
> - 部署指南：https://support.huaweicloud.com/vdas-mnft/vdas_01.html
> - 控制台：https://console.huaweicloud.com/
> 说明：华为页面为厂商公开自述；控制台需账号登录，本次只能确认登录入口，无法核对租户内真实菜单/计费/配额。没有统一基准的“亿级连接/百万并发”不与本仓库 20k 单机结果直接横比。

## 1. 华为公开能力拆解

### 1.1 智能网联 IoV

公开页面强调：

```text
统一平台：所有车型统一接入/维护/管理
海量接入：亿级车辆连接、百万级并发（厂商自述）
业务创新：六大服务套件
未来演进：新能源、V2X、自动驾驶
大数据分析与开放能力
```

对应产品组合不是单一网关，而是：

```text
IoT 接入 + TSP 业务 + 数据平台 + 开放 API + 云控制台/IAM/计费/运维
```

### 1.2 VDAS 车联网数据应用

公开部署指南明确：

```text
Emqtt 车云连接：
  T-BOX / ADAS / DSM / 行车记录仪
  GB/T 32960 / MQTT / HJ1239 / JT/T 808
  可定制扩展

TSP：
  车辆激活
  车主认证
  远程控制
  数字钥匙

大数据：
  实时监测
  用车检测
  安全行为分析
  运营分析
  湖仓一体/存算分离/实时入湖
```

### 1.3 控制台

```text
console.huaweicloud.com 是华为云统一控制台入口
需要账号/IAM/区域/计费上下文
公开抓取只得到登录壳，无法核对真实租户 UI
因此控制台只做“能力类型”对照，不宣称逐页对比
```

## 2. 功能差距矩阵

图例：● 已有/公开主推；◐ 子集或部分；○ 未见/未实现；? 公开资料不足。

| 能力 | 华为 IoV/VDAS | xingtu-tsp | 差距 | 优先级 |
| --- | --- | --- | --- | --- |
| 多协议车云接入 | ● GB32960/MQTT/HJ1239/JT808 | ◐ JT808 子集、809/32960 部分 | 大 | P0 |
| T-BOX/ADAS/DSM/记录仪 | ● 公开列出 | ○ 仅 JT808/1078 骨架 | 大 | P2 |
| 车辆激活 | ● TSP 模块 | ○ 有车辆 CRUD/终端绑定，无激活状态机 | 大 | P0 |
| 车主认证/车主绑定 | ● TSP 模块 | ◐ 有用户/RBAC/组织，无车主体系 | 大 | P0 |
| 数字钥匙 | ● TSP 模块 | ○ | 大 | P1 |
| 远程控制 | ● | ◐ 12 类指令，演示/网关下行 | 中 | P1 |
| OTA/设备影子 | ●（车云平台常见） | ○ | 大 | P1 |
| 实时监控/轨迹/围栏/告警 | ● | ● | 小 | — |
| 行程/驾驶行为 | ● | ◐ 行程/超速/急加减速 | 中 | P1 |
| 大数据/湖仓/实时分析 | ● 湖仓一体、PB 查询 | ◐ PG/Redis/TDengine/tsink | 大 | P2/外部 |
| 开放 API/生态 | ● 云生态/伙伴 | ◐ HTTP API/OpenAPI/Python SDK | 中 | P1 |
| 多租户/白标 | ● 云多租户/IAM | ◐ 组织品牌/API key/Webhook/Reseller | 中 | P1 |
| 统一控制台 | ● IAM/区域/计费/监控 | ◐ 自建 Web 控制台 | 中 | P2 |
| 移动端/车主 App | ● 生态/伙伴 | ○ | 大 | 外部 |
| 视频 AI/ADAS/DSM | ● 方案含视频设备 | ○/◐ 1078 帧骨架 | 大 | 外部 |
| V2X/自动驾驶演进 | ● 公开路线 | ○ | 大 | 外部 |
| 等保/合规 | ● 等保三安全服务 | ◐ JWT/RBAC/PII/TLS，无认证 | 大 | 外部 |
| 亿级连接/百万并发 | ● 厂商自述 | ◐ 20k 单机实测 | 大 | 外部/待验证 |
| 全球区域/多云 | ● 华为云区域 | ○ 自托管 | 大 | 外部 |

## 3. 性能对照口径

```text
华为：亿级连接、百万并发（公开自述，无可复现实验）
xingtu：2 vCPU/10GB Kiri，20k 连接稳定；50k 未通过
```

不能得出“xingtu 是华为的 1/5000”这类结论：

```text
连接数 != 位置吞吐 != API QPS != 视频并发
厂商未公开单集群压测方法
本仓库未做多源 IP/多节点
```

本仓库可验证的数据：

```text
5/50/200 终端 provisioning 全链路（SQLite/PG/MySQL）
20k 连接/心跳（Kiri 单机）
HTTP+JT808 443 req/s，p95 8.5ms
```

## 4. 实施规划

原则：

```text
先补“车-云-TSP”业务闭环，再谈数据平台/规模
每一步使用干净测试环境
每一步测试通过、更新文档/版本、提交 GitHub
外部依赖不伪造
```

### Step 0：评估与基线（本轮）

```text
差距矩阵
测试基线
干净环境规则
```

验收：

```text
文档提交
cargo test --all-targets 通过
工作区干净
```

执行结果（2026-12-12）：

```text
fmt                    clean
clippy --all-targets   clean
cargo test --all-targets 0 failed
lib                    334 passed
integration            67 passed
```

说明：

```text
测试使用 in-memory/temp SQLite，不依赖本地残留 data/
未启动本地 TSP/DB 服务
扫描器/控制台不在测试路径内
```

### Step 1：车辆激活与车主绑定（P0）——已实现

实现：

```text
vehicle_activation 表
POST /api/vehicles/{id}/activation
GET  /api/vehicles/{id}/activation
POST /api/vehicles/{id}/activate
SHA-256 一次性激活码 / 24h 过期 / 同码幂等 / 跨组织 403
激活用户自动写入 vehicle_owners；GET owners
```

文档：`docs/VEHICLE_ACTIVATION.md`

目标：

```text
vehicle_activation 状态机
  inactive -> pending -> active -> suspended
车主/用户与车辆绑定
激活码一次性校验
API：
  POST /api/vehicles/{id}/activation
  POST /api/vehicles/{id}/activate
  GET  /api/vehicles/{id}/activation
```

干净环境：

```text
临时 SQLite 文件（每个测试独立）
固定测试时钟/随机数（如需要）
```

测试：

```text
状态机合法/非法迁移
重复激活幂等
错误激活码拒绝
跨组织不可见
```

### Step 2：数字钥匙/远程控制授权（P1）——已实现

实现：

```text
vehicle_keys 表 / SHA-256 一次性 key
owner/driver/guest 默认权限
有效期 / 撤销 / 车辆绑定
POST /api/vehicles/{id}/key-commands (X-Vehicle-Key)
远程指令前鉴权 + 审计
```

文档：`docs/VEHICLE_KEYS.md`

目标：

```text
数字钥匙记录（owner/driver/guest）
权限（lock/unlock/start/AC）
有效期/撤销
远程控制前鉴权
```

测试：

```text
过期钥匙拒绝
撤销后拒绝
越权命令拒绝
审计落库
```

### Step 3：MQTT/HJ1239 接入适配（P0/P1）——部分实现

已实现：

```text
MQTT JSON 遥测桥（amqtt 本地 broker 端到端通过）
TSP_MQTT_URL/TOPIC/CLIENT_ID/用户名密码
VIN -> vehicle -> ingest_location
tsp/{vin}/ack
payload/URL 单测
```

未完成：

```text
HJ1239 二进制帧（外部规范）
mqtts/TLS/主题 ACL
```

文档：`docs/MQTT_BRIDGE.md`

目标：

```text
MQTT 设备接入适配层
HJ1239 帧适配（按可用规范）
统一转换到 LocationSample/Telemetry
```

外部依赖：

```text
HJ1239/合作方协议全文
真实 MQTT 设备
```

### Step 4：OTA/设备影子（P1）——已实现

```text
device_shadows desired/reported + version
ota_jobs pending/downloading/installed/failed
GET/PUT/POST API + 审计
```

文档：`docs/OTA_SHADOW.md`

```text
设备期望状态/上报状态
OTA 任务/批次/回执
失败重试/超时
```

### Step 5：数据应用（P2）——部分实现

已实现：

```text
GET /api/analytics/operations?days=7
车辆/上报车辆/telemetry points/里程/告警/行程
告警分类 / 安全行为 / TOP 车辆
```

未完成：

```text
湖仓/实时入湖/实时计算
维修知识图谱/运营应用
PB 级查询
```

文档：`docs/ANALYTICS.md`

```text
实时监测/用车检测/安全行为/运营分析
湖仓/实时入湖（外部组件）
```

### Step 6：规模/高可用（外部）——部分实现

已修正并复测：

```text
PG/MySQL 默认连接池 10 -> 50
acquire timeout 15s -> 30s
SQLite 保持 10
env 覆盖保留

PostgreSQL 50/50, 200/200
MySQL 50/50, 200/200
```

仍外部：

```text
多源 IP/多压测机
50k/100k/1M
PG/Redis 分片
多区域/SLA
```

```text
50k/100k/1M 多源多节点
PG/Redis 分片
多区域/SLA
```

### Step 7：控制台/生态（P2）——部分实现

已实现：

```text
GET/POST /api/users
PATCH/DELETE /api/users/{id}
角色 admin/operator/viewer
组织归属
防自删/最后管理员删除
IAM 审计
用户更新/删除/重置密码即时吊销 JWT/refresh（单节点）
```

未完成：

```text
管理员组织切换
华为云式 IAM 策略/角色继承
```

文档：`docs/IAM_USERS.md`

```text
IAM/多租户/计费/监控
移动端/地图/视频 AI（外部）
```

## 5. 每步执行规范

```text
1. 清理测试环境（临时 DB/容器/端口）
2. 实现最小垂直切片
3. 单元 + 集成测试
4. cargo fmt --check / clippy -D warnings / test
5. 更新本文件、API/矩阵、版本说明
6. git commit + push
7. 记录实测数据，不虚报
```

## 6. 外部依赖清单

```text
华为云账号/租户控制台（逐页 UI 对照）
HJ1239/MQTT 设备与协议全文
ADAS/DSM/视频设备与 AI 能力
等保/ISO/部标认证
多源 IP/多节点压测环境
地图/移动端/数字钥匙安全载体（SE/TEE）
```

---

交付审计：[HUAWEI_ICV_DELIVERY_AUDIT.md](HUAWEI_ICV_DELIVERY_AUDIT.md)
