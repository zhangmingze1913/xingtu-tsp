const { test, expect } = require('@playwright/test');

async function uiLogin(page) {
  await page.goto('/');
  await page.fill('#username', 'admin');
  await page.fill('#password', 'admin123');
  await page.click('#loginBtn');
  await expect(page.locator('#appView')).not.toHaveClass(/hidden/);
}

async function apiToken(request) {
  const response = await request.post('/api/auth/login', {
    data: { username: 'admin', password: 'admin123' }
  });
  expect(response.ok()).toBeTruthy();
  const body = await response.json();
  return body.token || body.access_token;
}

function suffix() {
  return Date.now().toString().slice(-6);
}

test('IAM create, reset and delete', async ({ page }) => {
  const username = `e2e${suffix()}`;
  await uiLogin(page);
  await page.click('[data-view="iam"]');
  await expect(page.locator('[data-action="add-user"]')).toBeVisible();

  await page.click('[data-action="add-user"]');
  await page.fill('#userForm [name="username"]', username);
  await page.fill('#userForm [name="password"]', 'e2epass123');
  await page.fill('#userForm [name="display_name"]', 'E2E User');
  await page.selectOption('#userForm [name="role"]', 'operator');
  await page.fill('#userForm [name="org_name"]', 'Org-E2E');
  await page.click('[data-action="save-user"]');
  await expect(page.locator('tbody')).toContainText(username);

  await page.click(`[data-action="reset-user"][data-name="${username}"]`);
  await page.fill('#resetPasswordForm [name="password"]', 'e2epass456');
  await page.click('[data-action="save-reset"]');
  await expect(page.locator('#modalRoot')).not.toHaveClass(/open/);

  await page.click(`[data-action="delete-user"][data-name="${username}"]`);
  await page.click('#confirmYes');
  await expect(page.locator('tbody')).not.toContainText(username);
});

test('vehicle create and detail', async ({ page }) => {
  const tail = suffix();
  const vin = `LSVAA2A41NX${tail}`;
  const plate = `E2E${tail.slice(-4)}`;
  await uiLogin(page);
  await page.click('[data-view="vehicles"]');
  await expect(page.locator('[data-action="add-vehicle"]')).toBeVisible();

  await page.click('[data-action="add-vehicle"]');
  await page.fill('#addVehicleForm [name="vin"]', vin);
  await page.fill('#addVehicleForm [name="plate_no"]', plate);
  await page.fill('#addVehicleForm [name="model"]', 'E2E-1');
  await page.fill('#addVehicleForm [name="driver_name"]', 'E2E Driver');
  await page.fill('#addVehicleForm [name="driver_phone"]', '13800138007');
  await page.fill('#addVehicleForm [name="org_name"]', 'Org-E2E');
  await page.click('#saveVehicleBtn');
  await expect(page.locator('#modalRoot')).not.toHaveClass(/open/);
  await expect(page.locator('tbody')).toContainText(plate);

  await page.click(`tr[data-action="vehicle-detail"]:has-text("${plate}")`);
  await expect(page.locator('#modalRoot h3')).toContainText('车辆档案');
  await expect(page.locator('#modalRoot')).toContainText(vin);
  await expect(page.locator('#modalRoot')).toContainText('设备影子');
  await expect(page.locator('#modalRoot')).toContainText('OTA 任务');
  await expect(page.locator('#modalRoot')).toContainText('车主与驾驶员');
  await page.click('[data-action="activation"]');
  await page.click('[data-action="issue-activation"]');
  await expect(page.locator('#activationCode')).toHaveValue(/^TSP-/);
  await page.click('[data-action="confirm-activation"]');
  await expect(page.locator('#modalRoot')).toContainText('车辆激活 · active');
  await page.click('[data-action="add-ota"]');
  await page.fill('#otaForm [name="version"]', '1.0.0');
  await page.fill('#otaForm [name="url"]', 'https://example.com/fw.bin');
  await page.fill('#otaForm [name="sha256"]', 'a'.repeat(64));
  await page.click('[data-action="save-ota"]');
  await expect(page.locator('#modalRoot')).toContainText('1.0.0');
  await page.click('[data-action="ota-report"]');
  await page.selectOption('#otaReportForm [name="status"]', 'installed');
  await page.click('[data-action="save-ota-report"]');
  await expect(page.locator('#modalRoot')).toContainText('已安装');
  await page.click('[data-action="edit-shadow"]');
  await page.fill('#shadowForm [name="desired"]', '{"ac":true}');
  await page.click('[data-action="save-shadow"]');
  await expect(page.locator('#modalRoot')).toContainText('"ac": true');
  await page.click('[data-action="add-key"]');
  await page.fill('#keyForm [name="subject_name"]', 'E2E Driver Key');
  await page.check('#keyForm input[name="permissions"][value="flash"]');
  await page.click('[data-action="save-key"]');
  await expect(page.locator('#modalRoot input[readonly]')).toHaveValue(/VK-/);
  await page.click('[data-action="key-done"]');
  await expect(page.locator('#modalRoot')).toContainText('E2E Driver Key');
  await expect(page.locator('#modalRoot')).toContainText('flash');
  await page.click('[data-action="bind-owner"]');
  await expect(page.locator('#ownerForm select[name="user_id"]')).toBeVisible();
  await page.click('button.modal-close');
  await expect(page.locator('#modalRoot')).not.toHaveClass(/open/);
});

test('alert acknowledge and command dispatch', async ({ page, request }) => {
  const token = await apiToken(request);
  const tail = suffix();
  const vin = `LSVAA2A41NX${tail}`;
  const plate = `ALT${tail.slice(-4)}`;
  const headers = { Authorization: `Bearer ${token}` };
  const vehicle = await request.post('/api/vehicles', {
    headers,
    data: {
      vin,
      plate_no: plate,
      model: 'ALT-1',
      driver_name: 'Alert Driver',
      driver_phone: '13800138008',
      org_name: 'Org-E2E'
    }
  });
  expect(vehicle.ok()).toBeTruthy();
  const vehicleId = (await vehicle.json()).id;
  const telemetry = await request.post('/api/telemetry', {
    headers,
    data: {
      vehicle_id: vehicleId,
      lat: 31.2304,
      lon: 121.4737,
      speed: 150,
      heading: 90,
      ignition: true,
      soc: 60
    }
  });
  expect(telemetry.ok()).toBeTruthy();

  await uiLogin(page);
  await page.click('[data-view="alerts"]');
  await expect(page.locator('[data-action="ack-alert"]').first()).toBeVisible();
  await page.locator('[data-action="ack-alert"]').first().click();
  await expect(page.locator('[data-action="ack-alert"]')).toHaveCount(0);

  await page.click('[data-view="commands"]');
  await expect(page.locator('[data-action="send-command"]')).toBeEnabled();
  await page.click('[data-action="send-command"]');
  await page.click('#confirmYes');
  await expect(page.locator('text=指令已下发')).toBeVisible();
});

test('live map and media page', async ({ page, request }) => {
  const token = await apiToken(request);
  const tail = suffix();
  const vin = `LSVAA2A41NX${tail}`;
  const plate = `MAP${tail.slice(-4)}`;
  const headers = { Authorization: `Bearer ${token}` };
  const vehicle = await request.post('/api/vehicles', {
    headers,
    data: {
      vin,
      plate_no: plate,
      model: 'MAP-1',
      driver_name: 'Map Driver',
      driver_phone: '13800138011',
      org_name: 'Org-E2E'
    }
  });
  expect(vehicle.ok()).toBeTruthy();
  const vehicleId = (await vehicle.json()).id;
  const telemetry = await request.post('/api/telemetry', {
    headers,
    data: {
      vehicle_id: vehicleId,
      lat: 31.2304,
      lon: 121.4737,
      speed: 35,
      heading: 90,
      ignition: true,
      soc: 70
    }
  });
  expect(telemetry.ok()).toBeTruthy();

  const errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });

  await uiLogin(page);
  await page.click('[data-view="live"]');
  await expect(page.locator('#liveMap')).toBeVisible();
  await page.click(`[data-action="select-live"][data-id="${vehicleId}"]`);
  await expect(page.locator('#livePlate')).toContainText(plate);
  const canvas = await page.locator('#liveMap').evaluate((el) => [el.width, el.height]);
  expect(canvas[0]).toBeGreaterThan(100);
  expect(canvas[1]).toBeGreaterThan(100);

  await page.click('[data-view="media"]');
  await expect(page.locator('iframe[src="/media"]')).toBeVisible();
  await page.waitForTimeout(800);
  expect(errors).toEqual([]);
});

test('mobile sidebar opens IAM', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await uiLogin(page);
  await expect(page.locator('#menuBtn')).toBeVisible();
  await page.click('#menuBtn');
  await expect(page.locator('#sidebar')).toHaveClass(/open/);
  await page.click('[data-view="iam"]');
  await expect(page.locator('[data-action="add-user"]')).toBeVisible();
  await expect(page.locator('#sidebar')).not.toHaveClass(/open/);
});

test('owner transfer through UI', async ({ page, request }) => {
  const token = await apiToken(request);
  const tail = suffix();
  const vin = `LSVAA2A41NX${tail}`;
  const plate = `TRF${tail.slice(-4)}`;
  const username = `newowner${tail}`;
  const headers = { Authorization: `Bearer ${token}` };
  const vehicle = await request.post('/api/vehicles', {
    headers,
    data: {
      vin,
      plate_no: plate,
      model: 'TRF-1',
      driver_name: 'Transfer',
      driver_phone: '13800138013',
      org_name: 'Org-E2E'
    }
  });
  expect(vehicle.ok()).toBeTruthy();
  const vehicleId = (await vehicle.json()).id;
  const issued = await request.post(`/api/vehicles/${vehicleId}/activation`, { headers });
  expect(issued.ok()).toBeTruthy();
  const code = (await issued.json()).code;
  const activated = await request.post(`/api/vehicles/${vehicleId}/activate`, {
    headers,
    data: { code }
  });
  expect(activated.ok()).toBeTruthy();

  const target = await request.post('/api/users', {
    headers,
    data: {
      username,
      password: 'newowner123',
      display_name: 'New Owner',
      role: 'operator',
      org_name: 'Org-E2E'
    }
  });
  expect(target.ok()).toBeTruthy();
  const targetId = (await target.json()).id;

  await uiLogin(page);
  await page.click('[data-view="vehicles"]');
  await page.fill('#vehicleSearch', plate);
  await page.waitForTimeout(500);
  await page.click(`tr[data-action="vehicle-detail"]:has-text("${plate}")`);
  await expect(page.locator('#modalRoot')).toContainText('车主与驾驶员');
  await page.click('[data-action="transfer-owner"]');
  await expect(page.locator('#transferOwnerForm')).toBeVisible();
  await page.selectOption('#transferOwnerForm [name="to_user_id"]', targetId);
  await page.click('[data-action="save-transfer"]');
  await expect(page.locator('#modalRoot')).toContainText(username);
  await expect(page.locator('#modalRoot')).toContainText('车主');
});

test('session survives page reload via refresh cookie', async ({ page }) => {
  await uiLogin(page);
  await page.reload({ waitUntil: 'domcontentloaded' });
  await expect(page.locator('#appView')).not.toHaveClass(/hidden/);
  await expect(page.locator('#loginView')).toBeHidden();
});

test('ota batch create and detail', async ({ page, request }) => {
  const token = await apiToken(request);
  const tail = suffix();
  const plates = [`OTA${tail.slice(-3)}0`, `OTA${tail.slice(-3)}1`];
  const headers = { Authorization: `Bearer ${token}` };
  for (let index = 0; index < 2; index += 1) {
    const response = await request.post('/api/vehicles', {
      headers,
      data: {
        vin: `LSVAA2A41NX${String(Number(tail) + index).padStart(6, '0')}`,
        plate_no: plates[index],
        model: 'OTA-BATCH',
        driver_name: 'Batch',
        driver_phone: '13800138017',
        org_name: 'Org-E2E'
      }
    });
    expect(response.ok()).toBeTruthy();
  }
  await uiLogin(page);
  await page.click('[data-view="ota"]');
  await page.waitForSelector('[data-action="add-ota-batch"]');
  await page.click('[data-action="add-ota-batch"]');
  await page.locator('#batchForm label', { hasText: plates[0] }).locator('input[name="vehicles"]').check();
  await page.locator('#batchForm label', { hasText: plates[1] }).locator('input[name="vehicles"]').check();
  await page.fill('#batchForm [name="version"]', '4.0.0');
  await page.fill('#batchForm [name="url"]', 'https://example.com/ota.bin');
  await page.fill('#batchForm [name="sha256"]', 'a'.repeat(64));
  await page.check('#batchForm [name="require_approval"]');
  await page.click('[data-action="save-ota-batch"]');
  await expect(page.locator('tbody')).toContainText('4.0.0');
  await page.click('tr[data-action="batch-detail"]:has-text("4.0.0")');
  await expect(page.locator('#modalRoot')).toContainText('OTA 批次 4.0.0');
  await expect(page.locator('#modalRoot')).toContainText('审批：pending');
  await expect(page.locator('#modalRoot tbody tr')).toHaveCount(2);
  await expect(page.locator('#modalRoot a[href$="/export"]')).toBeVisible();
  await page.click('[data-action="batch-approve"]');
  await expect(page.locator('#modalRoot')).toContainText('审批：approved');
});

test('admin org context scopes the vehicle list', async ({ page, request }) => {
  const token = await apiToken(request);
  const tail = suffix();
  const headers = { Authorization: `Bearer ${token}` };
  const plates = { 'Org-A': `ORGA${tail.slice(-4)}`, 'Org-B': `ORGB${tail.slice(-4)}` };
  let index = 0;
  for (const [org, plate] of Object.entries(plates)) {
    const response = await request.post('/api/vehicles', {
      headers,
      data: {
        vin: `LSVAA2A41NX${String(Number(tail) + index).padStart(6, '0')}`,
        plate_no: plate,
        model: 'ORG-E2E',
        driver_name: 'Org',
        driver_phone: '13800138021',
        org_name: org
      }
    });
    expect(response.ok()).toBeTruthy();
    index += 1;
  }
  await uiLogin(page);
  page.once('dialog', (dialog) => dialog.accept('Org-B'));
  await page.click('#orgContextBtn');
  await page.click('[data-view="vehicles"]');
  await page.fill('#vehicleSearch', plates['Org-B']);
  await page.waitForTimeout(500);
  await expect(page.locator('tbody')).toContainText(plates['Org-B']);
  await page.fill('#vehicleSearch', plates['Org-A']);
  await page.waitForTimeout(500);
  await expect(page.locator('tbody')).not.toContainText(plates['Org-A']);
});
