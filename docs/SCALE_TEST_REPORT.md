# 规模验证报告（截至 2026-11-30）

## 环境

```text
Kiri 0.2.2 / WSL2 Docker Engine
2 vCPU
10 GiB RAM
单机、单源 IP（Windows -> WSL 中继）
镜像 xingtu-tsp:kiri-current4（Rust 1.100 构建）
```

## 已验证

```text
3000 连接   3000/0
5000 连接   5000/0   12.46s
10000 连接  10000/0  27.88s  RSS 157 MiB
20000 连接  20000/0  91.95s  RSS 315.8 MiB
```

HTTP + JT808 混合：

```text
20 并发 x 20 轮
443.1 req/s
0 failed
p95 8.5 ms
RSS 57.52 MiB
```

## 未通过

```text
50000 连接：单机源端口/注册吞吐限制，实际只能到 2万~3万
```

原因：

```text
单源 IP 端口耗尽
Windows -> WSL 中继 RST
单进程 SQLite/注册写入
2 vCPU 不足
```

## DoD 对照

| 目标 | 状态 | 证据 |
| --- | --- | --- |
| 50k 稳定 30–60 分钟 | 未达成 | 单机 20k 稳定；50k 受源端口/资源限制 |
| 100k 压测报告 | 未达成 | 需要多源 IP/多压测机 |
| 1M 分布式 | 外部依赖 | 需要多节点网关/DB/Redis 分片/25GbE |

## 外部环境要求

```text
多台压测机（独立源 IP）
Kiri/K8s 多节点
网关无状态水平扩展
PostgreSQL/Redis 分片
25GbE 网络
独立可观测性栈
```

## 结论

```text
20k 单机结果可复现
50k/100k/1M 不能由当前单机 2vCPU/10GB 环境证明
不应把 20k 宣传为 50k 或 1M
```

1M 连接必须在分布式环境验证后单独声明，当前不声明。


## 分布式压测编排

`jt808_load` 支持终端编号分片：

```text
TSP_LOAD_START_INDEX=10000
TSP_LOAD_TERMINALS=10000
```

多台压测机使用不同 START_INDEX，避免重复注册同一批终端。

仍需：

```text
多源公网 IP
每台压测机独立端口范围
网关多副本
```


## 全链路定位压测

```text
TSP_LOAD_LOCATIONS=10
TSP_LOAD_LOCATION_INTERVAL_MS=1000
```

每个虚拟终端在鉴权后持续发送 0x0200，等待 0x8001，再按间隔发送。
默认 0，保持原有注册/心跳压测语义。

前置条件：虚拟终端必须已绑定车辆，否则 0x0200 会被网关拒绝。
当前 `jt808_load` 不负责创建车辆/绑定，需外部 provisioning。


## 小规模 provisioning 全链路实测（2026-11-30）

环境：本机 SQLite / 127.0.0.1。

```text
TSP_LOAD_PROVISION=true
TSP_LOAD_TERMINALS=5
TSP_LOAD_LOCATIONS=2
TSP_LOAD_HEARTBEATS=0
```

流程：

```text
注册 0x0100
鉴权 0x0102
API 创建车辆
POST /api/terminals/{phone}/bind
0x0200 x2
0x8001 result=0
```

结果：

```text
5 terminals / 2 locations:   ok=5 failed=0
50 terminals / 1 location:   ok=50 failed=0
200 terminals / 1 location:  ok=200 failed=0
```

说明：

```text
验证了 provisioning + 位置入库链路
不是 20k/50k/1M
绑定传播/SQLite 写锁偶发首点拒绝，已加 3 次退避重试（300/600/900ms）
```


## PostgreSQL / MySQL provisioning 全链路

环境：

```text
PostgreSQL 16-alpine / MySQL 8.0
WSL2 Kiri 容器，映射 5432 / 3306
TSP_DB_MAX_CONNECTIONS=100
TSP_DB_ACQUIRE_TIMEOUT_SECS=60
TSP_DEMO_MODE=false
```

流程：

```text
注册 0x0100 -> 鉴权 0x0102 -> 创建车辆 -> phone 绑定 -> 0x0200 -> 0x8001
```

结果：

| 数据库 | 50 终端 | 200 终端 |
| --- | --- | --- |
| SQLite | 50/50 | 200/200 |
| PostgreSQL 16 | 50/50 | 200/200 |
| MySQL 8.0 | 50/50 | 200/200 |

重要发现：

```text
PostgreSQL 默认 AnyPool max=10、acquire=15s
200 并发 provisioning 会 pool timeout，出现 create vehicle 500
调大 max=100、acquire=60s 并关闭 demo 模拟器后 200/200
```

代码默认值已修正（2026-12-13）：

```text
SQLite    max=10, acquire=30s
PostgreSQL/MySQL max=50, acquire=30s
TSP_DB_MAX_CONNECTIONS / TSP_DB_ACQUIRE_TIMEOUT_SECS 仍可覆盖
```


这不是 20k/50k/1M；仍是本地 SQLite/PG/MySQL 小规模全链路验证。


## 默认连接池 50 复测（2026-12-13）

环境：

```text
PostgreSQL 16-alpine / MySQL 8.0
WSL2 容器，Windows 通过 WSL IP 访问
不设置 TSP_DB_MAX_CONNECTIONS / ACQUIRE_TIMEOUT
TSP_DEMO_MODE=false
```

结果：

| 数据库 | 50 终端 | 200 终端 |
| --- | --- | --- |
| PostgreSQL 16 | 50/50 | 200/200 |
| MySQL 8.0 | 50/50 | 200/200 |

结论：

```text
PG/MySQL 默认 max=50、acquire=30s 足以支撑 200 终端 provisioning
仍不是 20k/50k/1M 证明
```
