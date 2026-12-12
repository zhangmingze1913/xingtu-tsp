# MQTT 遥测桥（Step 3，部分）

> 版本：0.1.0（2026-12-12）
> 对照：华为云 VDAS 的 EMQTT 多协议接入
> 范围：MQTT JSON 遥测入站；HJ1239 二进制帧未实现。

## 启动

```text
TSP_MQTT_URL=mqtt://127.0.0.1:1883
TSP_MQTT_TOPIC=tsp/+/telemetry
TSP_MQTT_CLIENT_ID=xingtu-tsp-1
TSP_MQTT_USERNAME=optional
TSP_MQTT_PASSWORD=optional
```

不配置 `TSP_MQTT_URL` 时桥不启动。

## Payload

```json
{
  "vin": "LSVAA123456789012",
  "ts": "2026-12-12T12:00:00+08:00",
  "lat": 31.2304,
  "lon": 121.4737,
  "speed": 30.0,
  "heading": 90.0,
  "ignition": true,
  "soc": 60.0,
  "odometer_km": 1234.5
}
```

规则：

```text
VIN 必填
lat -90..90, lon -180..180
speed 0..300
payload <= 64 KiB
```

## 处理

```text
subscribe QoS1
JSON 校验
VIN -> vehicle_id
ingest_location(source=mqtt)
publish tsp/{vin}/ack (QoS0)
```

## 测试

```text
json_payload_is_validated
mqtt_urls_are_parsed
```

实测（2026-12-12，隔离 SQLite + amqtt broker）：

```text
broker  mqtt://127.0.0.1:1883
topic   tsp/LSVAA2A41NXMQTT01/telemetry
发布    amqtt_pub -f payload.json
结果    vehicle state: moving, lat/lon/speed/soc 入库
```

注意：PowerShell 直接 `-m` 传 JSON 会丢引号，测试使用 `-f` 文件发布。

未完成：

```text
无 Mosquitto，使用 amqtt 验证（仅本地测试）
HJ1239 帧解析（需规范/设备）
TLS mqtts:// / 客户端证书
按设备鉴权/主题 ACL
```

## HJ1239

```text
需要 HJ1239 全文/真实设备/平台接入说明
当前不猜测二进制布局
```
