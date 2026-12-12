# 运营分析 API（Step 5）

> 版本：0.1.0（2026-12-12）
> 对照：华为云 VDAS 的实时监测/用车检测/安全行为/运营分析
> 范围：基于现有 telemetry/alerts/trips 的聚合；不含湖仓/实时计算。

## API

```http
GET /api/analytics/operations?days=7
Authorization: Bearer <JWT>
```

`days`：1..90，默认 7。

## 返回

```json
{
  "generated_at": "...",
  "from": "...",
  "fleet": {
    "vehicles": 2,
    "reporting_vehicles": 2,
    "telemetry_points": 3,
    "distance_km": 30.0,
    "alerts": 0,
    "trips": 0
  },
  "alerts_by_type": [],
  "safety": [],
  "top_vehicles": [
    {"vehicle_id":"...","plate_no":"...","telemetry_points":2,"distance_km":30.0}
  ]
}
```

## 口径

```text
vehicles: 组织内车辆总数
reporting_vehicles: 周期内有 telemetry 的车辆
telemetry_points: 周期内位置点
distance_km: 每车 MAX(odometer)-MIN(odometer) 求和
alerts: 周期内告警
trips: 周期内 start_ts 的行程
safety: overspeed/harsh_brake/collision
top_vehicles: 按位置点数排序，最多 10
```

组织隔离：

```text
admin -> 全部
其他 -> 本 org
```

## 测试

```text
operations_analytics_aggregates_fleet
```

覆盖：

```text
2 车 / 3 点
distance 100->130 = 30km
TOP 列表
```

## 限制

```text
未做湖仓/实时入湖
未做维修知识图谱
未做 PB 级查询
里程按 odometer 差值，忽略重置
未做缓存/预聚合
```
