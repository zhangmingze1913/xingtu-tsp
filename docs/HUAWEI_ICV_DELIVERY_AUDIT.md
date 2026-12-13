# 华为 IoV/VDAS 对标交付审计

> 审计日期：2026-12-13
> 仓库基线：`cc3a76f`
> 对照：
> - https://www.huaweicloud.com/product/iot/icv.html
> - https://www.huaweicloud.com/solution/implementations/vdas.html
> - https://console.huaweicloud.com/
> 结论：完成“评估 + 内部可实施差距”闭环；外部依赖/认证/规模能力未完成，不能称为华为对等产品。

## 1. 总览

| 步骤 | 状态 | 提交 | 验证 |
| --- | --- | --- | --- |
| 差距评估/规划 | 完成 | `15b20dd` | 文档/能力矩阵 |
| 车辆激活/车主绑定 | 完成（内部） | `944b2cd` | 3 类测试 |
| 数字钥匙/远控授权 | 完成（内部） | `cb01dbe` | 3 类测试 |
| MQTT JSON 接入 | 完成（JSON） | `58c8443` `0f01c9e` | 真实 amqtt 端到端 |
| 设备影子/OTA | 完成（内部） | `b14a0bc` | 生命周期测试 |
| 运营分析 | 部分 | `3b47f94` | 聚合测试 |
| 连接池默认值 | 完成（200 终端） | `2895ab1` `aa2c298` | PG/MySQL 200/200 |
| IAM 用户管理 | 完成（内部+Web） | `c256ba8` `c38ff56` `20a528e` | API + Chromium E2E |
| Web IAM/WS 修复 | 完成 | `9c5b906` `ca33da2` | Playwright E2E |
| 控制台/生态对齐 | 部分 | 多次提交 | IAM/车辆详情/钥匙/OTA 批次/影子/分析 |

## 2. 当前可复现能力

### 2.1 车辆与钥匙

```text
POST /api/vehicles/{id}/activation
GET  /api/vehicles/{id}/activation
POST /api/vehicles/{id}/activate

POST /api/vehicles/{id}/keys
GET  /api/vehicles/{id}/keys
DELETE /api/vehicles/{id}/keys/{key_id}
POST /api/vehicles/{id}/key-commands
```

```text
一次性激活码 SHA-256 / 24h / 同码幂等
owner/driver/guest 权限
钥匙有效期/撤销/车辆绑定
X-Vehicle-Key 无 JWT 远控
```

### 2.2 设备影子/OTA

```text
GET  /api/vehicles/{id}/shadow
PUT  /api/vehicles/{id}/shadow/desired
POST /api/vehicles/{id}/shadow/reported

POST /api/vehicles/{id}/ota
GET  /api/vehicles/{id}/ota
POST /api/vehicles/{id}/ota/{job_id}/report
```

```text
desired/reported + version
OTA pending/downloading/installed/failed
终态保护
```

### 2.3 MQTT

```text
TSP_MQTT_URL=mqtt://host:1883
TSP_MQTT_TOPIC=tsp/+/telemetry
VIN -> vehicle -> ingest_location
tsp/{vin}/ack
```

实测：

```text
amqtt broker
VIN 映射成功
state: moving
lat/lon/speed/soc 入库
```

### 2.4 分析

```text
GET /api/analytics/operations?days=7
车辆/上报车辆/位置点/里程/告警/行程
告警分类/安全行为/TOP 车辆
```

### 2.5 IAM

```text
GET/POST /api/users
PATCH/DELETE /api/users/{id}
PUT /api/users/{id}/password
Web 用户管理页（admin）
```

```text
角色/组织
最后管理员保护
自删保护
更新/删除/重置密码即时吊销 JWT/refresh（单节点）
```

## 3. 测试证据

最终基线：

```text
node --check web/app.js  ok
fmt                      clean
clippy --all-targets     clean
cargo test --all-targets 0 failed
lib                      343 passed
integration              74 passed
```

数据库：

```text
PostgreSQL 16 默认 pool=50: 50/50, 200/200
MySQL 8.0     默认 pool=50: 50/50, 200/200
```

浏览器：

```text
Chromium headless
登录 -> IAM -> 新建 -> 重置 -> 删除
无 console/page error
```

CI：

```text
GitHub Actions run 49028216248
test success（Rust 1.100.1 / Linux）
e2e success（Playwright）
```

## 4. 外部依赖 / 未完成

### 4.1 协议/设备

```text
HJ1239 二进制帧（缺权威规范/真实设备）
ADAS/DSM/行车记录仪
JT/T 1078 完整媒体/对讲
V2X/自动驾驶
数字钥匙 SE/TEE/手机安全载体
```

### 4.2 数据/规模

```text
湖仓一体/实时入湖/流计算
PB 级查询
50k/100k/1M 多源多节点
PG/Redis 分片
多区域/容灾/SLA
```

### 4.3 控制台/生态

```text
华为云租户控制台逐页对照（需账号）
IAM 策略/角色继承
计费/配额/工单
移动端/车主 App
地图/视频 AI 生态
```

### 4.4 合规

```text
JT/T 808 全量
JT/T 809
GB/T 32960
JT/T 1078
GB/T 19056
等保/平台符合性检测
ISO/功能安全
```

## 5. 残余风险

```text
1. 前端 token 已改为 HttpOnly Cookie（access/refresh），localStorage 不含 token
2. IAM 吊销已用 Redis 传播，但 Redis 故障时鉴权会失败；双节点吊销已于 2026-12-13 验证
3. OTA 无固件签名验证/差分升级
4. MQTT 无 TLS/客户端证书/主题 ACL
5. 分析里程按 odometer 差值，忽略重置
6. 浏览器 E2E 已覆盖 IAM/车辆/告警/远控/地图/媒体/移动端/车主转让/OTA 批次
7. 20k 单机数据不是 50k/1M 证明
8. 华为“亿级连接/百万并发”为厂商自述，未独立复现
```

## 6. 结论

```text
已完成：评估、规划、内部 P0/P1 垂直切片、每步测试/文档/提交
未完成：HJ1239、湖仓、50k/1M、移动端/视频/V2X、认证
```

当前定位：

```text
可运行、可测试、可审计的 TSP 参考实现
不是华为云 IoV/VDAS 的对等替代品
```

下一步优先级：

```text
1. 修复 localStorage token / CSP（重新做安全修复，不整体回退）
3. 浏览器 E2E 覆盖核心运营页
4. HJ1239/设备接入（拿到规范后）
5. 多源 50k 压测（拿到环境后）
```


## 7. 交付冻结（2026-12-13）

内部可实施的对标步骤已完成：

```text
车辆激活/车主绑定/转让
数字钥匙/权限/撤销/nonce
设备影子/OTA 创建与回执
运营分析
MQTT JSON 接入
IAM 用户/密码/吊销/Redis 传播
浏览器 E2E 6 个场景
CI test + e2e 双绿
```

最终验证：

```text
lib                    346 passed
integration            75 passed
Playwright              6 passed
GitHub Actions          run 49046282646 success
```

外部未完成：

```text
HJ1239 规范/设备
50k/100k/1M 多源多节点
湖仓/实时入湖
移动端/视频 AI/V2X
等保/部标认证
华为租户控制台逐页对照
```

结论：

```text
本轮目标范围内（评估、规划、内部步骤、每步测试/文档/提交）已完成。
外部能力未实现，也未声明为已完成。
```


## 8. 0.3.8 追加交付（2026-12-13）

```text
OTA 批次：创建/详情/暂停/恢复/取消/失败重试/回滚/灰度/Web 控制台
安全：HttpOnly access+refresh Cookie、双提交 CSRF、CSP 自动哈希
性能：批次详情单 JOIN、审计索引、鉴权负缓存
版本：0.3.8
```

最终验证：

```text
lib                    347 passed
integration            79 passed
Playwright              8 passed
GitHub Actions          run 49085008785 success
```
