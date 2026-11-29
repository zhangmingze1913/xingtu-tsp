# 白标品牌配置（Phase 4 起点）

## 环境变量

```text
TSP_BRAND_NAME=星途车联
TSP_BRAND_LOGO_URL=https://cdn.example/logo.svg
TSP_BRAND_PRIMARY_COLOR=#22d3ee
```

## API

```http
GET /api/branding
```

无需登录，返回：

```json
{"name":"星途车联","logo_url":"...","primary_color":"#22d3ee"}
```

## 边界

```text
当前是部署级品牌，不是租户级覆盖
没有后台编辑/图片上传
没有 reseller/计费
前端尚未消费该接口
```

下一阶段：

```text
tenant_branding 表 + org 维度覆盖
管理员编辑 API
前端启动时读取品牌
```
