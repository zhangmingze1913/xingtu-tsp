# Changelog

## 1.0.0 - 2026-12-13

首个自托管 1.0：内部规划功能闭环。

- OTA 批次：导出、审批、暂停/恢复/取消/失败重试/回滚、百分比/车型灰度、Web 控制台
- 数字钥匙：续期、轮换（旧 key 同事务撤销）
- 管理员组织上下文切换
- HttpOnly Cookie + CSRF + 自动 CSP 哈希
- 版本化迁移 0001..0040
- 已知外部依赖不纳入 1.0 声明：HJ1239、50k/1M、湖仓、等保/部标、华为控制台逐页对照

## 0.4.4 - 2026-12-13

- 管理员组织上下文：X-Org-Context 限定 org_filter，前端可切换
- 组织切换 E2E

## 0.4.3 - 2026-12-13

- OTA 批次支持按车型分组灰度
- 控制台按车型/百分比灰度操作

## 0.4.2 - 2026-12-13

- 数字钥匙续期（总生命周期上限 8760h）
- 数字钥匙轮换：新 key + 旧 key 同事务撤销
- 控制台续期/轮换操作

## 0.4.1 - 2026-12-13

- OTA 批次审批流：require_approval、管理员 approve/reject、任务暂停/取消
- 控制台审批状态与操作

## 0.4.0 - 2026-12-13

- OTA 批次 CSV 导出（API + 控制台入口）
- 1.0 规划文档

## 0.3.8 - 2026-12-13

- OTA 批次 Web 页面：多车创建、详情、暂停/恢复/取消/重试/回滚
- 新增 OTA 批次创建/详情 E2E

## 0.3.7 - 2026-12-13

- OTA 批次灰度：按 percent 放行 pending，其余 paused，可后续 resume

## 0.3.6 - 2026-12-13

- OTA 批次回滚：每车回退到最近 installed 版本，创建 pending job；无历史跳过

## 0.3.5 - 2026-12-13

- OTA 批次失败重试：failed -> 新 pending job，事务更新批次关联

## 0.3.4 - 2026-12-13

- OTA 批次暂停/恢复：pending <-> paused，暂停期间拒绝回执

## 0.3.3 - 2026-12-13

- 新增 OTA 批次取消：pending/downloading -> cancelled，终态不变

## 0.3.2 - 2026-12-13

- OTA 批次详情改为单次 JOIN，移除最多 100 次 N+1 job 查询

## 0.3.1 - 2026-12-13

- OTA 批次改为单事务：批次/job/关联项全成功或全回滚

## 0.3.0 - 2026-12-13

- 新增 OTA 批次：1..=100 辆车、同组织、每车独立 job、批次状态查询
- 新增批次 DB 表/API/集成测试

## 0.2.1 - 2026-12-13

- CSP 播放器内联脚本哈希改为启动时自动计算，移除手工维护
- 新增 media CSP 单测与安全头 sha256 断言

## 0.2.0 - 2026-12-13

### Added

- 车辆激活、车主自动绑定、车主/驾驶员管理、车主转让
- 数字钥匙：owner/driver/guest、命令权限、TTL、撤销、nonce 防重放
- 设备影子 desired/reported/version 与 Web 编辑
- OTA 任务创建、状态回执、Web 创建/回执
- 运营分析聚合 API
- MQTT JSON 遥测桥
- IAM 用户管理、密码重置、即时吊销、Redis 跨节点传播
- Playwright E2E 套件与 CI e2e job

### Security

- HttpOnly access/refresh Cookie，localStorage 不再保存 token
- 双提交 CSRF（tsp_csrf + X-CSRF-Token）
- CSP、nosniff、SAMEORIGIN、no-referrer、Permissions-Policy；production HSTS
- 激活失败限流（5 次/15 分钟）
- 数字钥匙 nonce 必填与过期清理

### Performance

- PostgreSQL/MySQL 默认连接池 10 -> 50，acquire 30s
- audit_logs(action,target,created_at) 索引
- 集群用户吊销 Redis 查询 5 秒负缓存

### Breaking

- 数字钥匙远控需要 `X-Vehicle-Nonce`
- 浏览器 Cookie 认证；API 客户端仍可用 Bearer
