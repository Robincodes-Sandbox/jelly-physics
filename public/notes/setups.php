<?php
// Named simulation setup storage, kept outside public/ in setups/<slug>.json so both the browser
// viewer and local tools/agents can inspect, load, and delete saved states.
header('Content-Type: application/json');
header('Cache-Control: no-store');

const MAX_BODY_BYTES = 16 * 1024 * 1024;

function fail(string $why, int $code = 400): never {
    http_response_code($code);
    echo json_encode(['error' => $why]);
    exit;
}

$ip = $_SERVER['REMOTE_ADDR'] ?? '';
if (!filter_var($ip, FILTER_VALIDATE_IP) || filter_var($ip, FILTER_VALIDATE_IP, FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE)) {
    fail('local network only', 403);
}

$root = dirname(__DIR__, 2) . '/setups';
if (!is_dir($root) && !mkdir($root, 0755, true)) {
    fail('could not create setups directory', 500);
}

function valid_id(string $id): bool {
    return (bool)preg_match('/^[a-z0-9][a-z0-9_-]{0,63}$/', $id);
}

function slugify(string $name): string {
    $s = strtolower(trim($name));
    $s = preg_replace('/[^a-z0-9]+/', '-', $s);
    $s = trim((string)$s, '-_');
    if ($s === '') {
        $s = 'setup-' . gmdate('Ymd-His');
    }
    return substr($s, 0, 64);
}

$method = $_SERVER['REQUEST_METHOD'] ?? 'GET';

if ($method === 'GET') {
    $id = (string)($_GET['id'] ?? '');
    if ($id !== '') {
        if (!valid_id($id)) fail('invalid setup id');
        $path = "$root/$id.json";
        if (!is_file($path)) fail('setup not found', 404);
        readfile($path);
        exit;
    }

    $items = [];
    foreach (glob("$root/*.json") ?: [] as $path) {
        $raw = @file_get_contents($path);
        if ($raw === false) continue;
        $doc = json_decode($raw, true);
        if (!is_array($doc)) continue;
        unset($doc['data_b64']);
        if (!isset($doc['id'])) $doc['id'] = basename($path, '.json');
        if (!isset($doc['name'])) $doc['name'] = $doc['id'];
        $items[] = $doc;
    }
    usort($items, fn($a, $b) => strcmp((string)($b['saved'] ?? ''), (string)($a['saved'] ?? '')));
    echo json_encode(['setups' => $items, 'dir' => $root], JSON_UNESCAPED_SLASHES);
    exit;
}

if ($method === 'POST') {
    $raw = file_get_contents('php://input');
    if ($raw === false) fail('empty body');
    if (strlen($raw) > MAX_BODY_BYTES) fail('setup exceeds 16 MB limit', 413);
    $body = json_decode($raw, true);
    if (!is_array($body)) fail('invalid json');
    $action = (string)($body['action'] ?? '');

    if ($action === 'save') {
        $name = trim((string)($body['name'] ?? ''));
        if ($name === '') fail('name is required');
        $name = substr($name, 0, 64);
        $id = isset($body['id']) && valid_id((string)$body['id']) ? (string)$body['id'] : slugify($name);
        $data = (string)($body['data_b64'] ?? '');
        if ($data === '') fail('missing snapshot data');
        $meta = is_array($body['meta'] ?? null) ? $body['meta'] : [];

        $doc = [
            'version' => 1,
            'id' => $id,
            'name' => $name,
            'saved' => gmdate('c'),
            'w' => (int)($meta['w'] ?? 0),
            'h' => (int)($meta['h'] ?? 0),
            'density' => (int)($meta['density'] ?? 1),
            'scale' => (string)($meta['scale'] ?? '2.5'),
            'backdrop' => (string)($meta['backdrop'] ?? 'hall'),
            'paused' => !empty($meta['paused']),
            'particles' => (int)($meta['particles'] ?? 0),
            'bodies' => (int)($meta['bodies'] ?? 0),
            'ground_px' => (int)($meta['ground_px'] ?? 0),
            'materials_used' => is_array($meta['materials_used'] ?? null) ? array_values($meta['materials_used']) : [],
            'data_b64' => $data,
        ];
        $encoded = json_encode($doc, JSON_UNESCAPED_SLASHES);
        if ($encoded === false) fail('encode failed', 500);
        $path = "$root/$id.json";
        $tmp = "$root/.$id." . getmypid() . ".tmp";
        if (file_put_contents($tmp, $encoded) === false || !rename($tmp, $path)) {
            @unlink($tmp);
            fail('could not write setup file', 500);
        }
        unset($doc['data_b64']);
        echo json_encode(['ok' => true, 'setup' => $doc, 'bytes' => strlen($encoded)], JSON_UNESCAPED_SLASHES);
        exit;
    }

    if ($action === 'delete') {
        $id = (string)($body['id'] ?? '');
        if (!valid_id($id)) fail('invalid setup id');
        $path = "$root/$id.json";
        if (is_file($path) && !unlink($path)) fail('could not delete setup', 500);
        echo json_encode(['ok' => true, 'id' => $id]);
        exit;
    }

    fail('unknown action');
}

fail('method not allowed', 405);
