<?php
// One file of a recording for the viewer's replay (ADR 0049): ?id=<id>&f=meta|log.
$id = $_GET['id'] ?? '';
$f = ['meta' => 'meta.json', 'log' => 'log.json.gz'][$_GET['f'] ?? ''] ?? null;
if (!preg_match('/^\d{4}-\d{2}-\d{2}-\d{6}(-\d+)?$/', $id) || !$f) {
    http_response_code(400);
    exit;
}
$path = dirname(__DIR__, 2) . "/recordings/$id/$f";
if (!is_file($path)) {
    http_response_code(404);
    exit;
}
header('Content-Type: ' . ($f === 'meta.json' ? 'application/json' : 'application/gzip'));
header('Content-Length: ' . filesize($path));
readfile($path);
