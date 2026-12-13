# 设备影子与 OTA（Step 4）

> 版本：0.1.0（2026-12-12）
> 对照：华为云 VDAS 的设备管理/OTA 能力
> 范围：desired/reported shadow、版本号、OTA 任务与回执状态机；不包含固件签名验证/差分升级/灰度批次。

## 批次

```http
GET  /api/ota/batches
POST /api/ota/batches
GET  /api/ota/batches/{id}
POST /api/ota/batches/{id}/cancel
POST /api/ota/batches/{id}/pause
POST /api/ota/batches/{id}/resume
POST /api/ota/batches/{id}/retry
POST /api/ota/batches/{id}/rollback
POST /api/ota/batches/{id}/gray
GET  /api/ota/batches/{id}/export
POST /api/ota/batches/{id}/approve
POST /api/ota/batches/{id}/reject
```

取消：

```text
将 batch 内 pending/downloading job 置为 cancelled
终态 job 不变
暂停：pending -> paused；恢复：paused -> pending
paused job 不能回执
取消覆盖 pending/paused/downloading
重试：failed job 创建新 pending job 并替换批次关联
回滚：每车找最近 installed 版本，创建 pending job；无历史则跳过
灰度：按 percent 或车型 model 保留 pending，其余置 paused；resume 可继续放量
导出：vehicle_id/version/status/error/时间 CSV
审批：require_approval=true 时批次 pending、任务 paused；管理员 approve -> pending，reject -> cancelled
```

创建：

```json
{
  "vehicle_ids": ["veh-1", "veh-2"],
  "version": "2.0.0",
  "url": "https://example.com/fw.bin",
  "sha256": "64-hex"
}
```

规则：

```text
1..=100 辆车，去重
同一批次必须同组织
为每辆车创建独立 OTA job
批次查询返回每辆车的 job 状态（单次 JOIN，无 N+1）
```

## 设备影子

```http
GET  /api/vehicles/{id}/shadow
PUT  /api/vehicles/{id}/shadow/desired
POST /api/vehicles/{id}/shadow/reported
```

示例：

```json
PUT /api/vehicles/veh/shadow/desired
{"ac": true, "target_soc": 80}
```

```json
POST /api/vehicles/veh/shadow/reported
{"ac": true, "soc": 79}
```

返回：

```json
{
  "vehicle_id": "veh",
  "desired": {"ac": true, "target_soc": 80},
  "reported": {"ac": true, "soc": 79},
  "version": 2,
  "updated_at": "..."
}
```

规则：

```text
desired/reported 必须是 JSON object
每次更新 version+1
desired 更新不覆盖 reported，反之亦然
无记录时 version=0
```

## OTA

```http
POST /api/vehicles/{id}/ota
GET  /api/vehicles/{id}/ota
POST /api/vehicles/{id}/ota/{job_id}/report
```

创建：

```json
{
  "version": "1.2.3",
  "url": "https://example.com/fw.bin",
  "sha256": "64-hex"
}
```

状态机：

```text
pending -> downloading -> installed
pending -> installed
pending -> failed
downloading -> failed
installed/failed 为终态
failed 必须带 error
```

限制：

```text
url 仅 http(s)，<=512
sha256 必须 64 hex
任务不执行下载，下载由终端完成
```

## 数据表

```text
device_shadows
  vehicle_id PK
  desired_json / reported_json
  version
  updated_at

ota_jobs
  id PK
  vehicle_id / org_name
  firmware_version
  url / sha256
  status
  created_by / error
  created_at / updated_at / completed_at
```

## 测试

```text
shadow_and_ota_lifecycle
shadow_roundtrips_and_versions
ota_status_is_scoped_to_vehicle
```

覆盖：

```text
shadow version 0/1/2
desired/reported 合并语义
OTA 创建/列表
非法 sha 400
downloading -> installed
终态后再回执 409
跨车辆 OTA 更新拒绝
```

## Web 可见性

车辆详情只读展示：

```text
设备影子 desired/reported/version
车辆详情“编辑期望状态”入口（desired JSON）
OTA 任务版本/状态/错误/时间
车辆详情“创建 OTA”入口（版本/URL/SHA-256）
OTA 批次页面：多车创建、详情、暂停/恢复/取消/重试/回滚
OTA 回执入口（downloading/installed/failed）
```

## 限制

```text
未做固件签名验证
未做差分升级
未做批次/灰度/暂停
未做设备侧下载/安装执行器
未做 OTA 任务超时扫描
```
