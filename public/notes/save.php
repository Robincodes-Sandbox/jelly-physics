<?php
// A session recording from the viewer (ADR 0049), kept outside public/ in recordings/<id>/: meta.json, note.txt,
// log.json.gz, voice.webm, still-*.webp, status.json. Only those names are written; the whole is capped.
header('Content-Type: application/json');
const MAX_BYTES = 6 * 1024 * 1024;
const MAX_STILLS = 12;

function fail(string $why, int $code = 400): never {
    http_response_code($code);
    echo json_encode(['error' => $why]);
    exit;
}

$ip = $_SERVER['REMOTE_ADDR'] ?? '';
if (!filter_var($ip, FILTER_VALIDATE_IP) || filter_var($ip, FILTER_VALIDATE_IP, FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE)) {
    fail('local network only', 403);
}
if (($_SERVER['REQUEST_METHOD'] ?? '') !== 'POST') fail('POST only', 405);

$meta = json_decode($_POST['meta'] ?? '', true);
if (!is_array($meta)) fail('no meta');
$note = substr((string)($_POST['note'] ?? ''), 0, 20000);

$files = [];
foreach (['log' => 'log.json.gz', 'voice' => 'voice.webm'] as $field => $name) {
    if (isset($_FILES[$field]) && $_FILES[$field]['error'] === UPLOAD_ERR_OK) $files[$name] = $_FILES[$field]['tmp_name'];
}
if (isset($_FILES['stills'])) {
    foreach (array_slice($_FILES['stills']['name'], 0, MAX_STILLS, true) as $i => $n) {
        if ($_FILES['stills']['error'][$i] !== UPLOAD_ERR_OK) continue;
        if (!preg_match('/^still-\d{6}-t\d{1,9}\.webp$/', $n)) continue;
        $files[$n] = $_FILES['stills']['tmp_name'][$i];
    }
}
$bytes = strlen($note) + strlen($_POST['meta']);
foreach ($files as $tmp) $bytes += filesize($tmp);
if ($bytes > MAX_BYTES) fail('over ' . MAX_BYTES . ' bytes');

$root = dirname(__DIR__, 2) . '/recordings';
if (!is_dir($root) && !mkdir($root, 0755)) fail('no recordings folder', 500);
$base = gmdate('Y-m-d-His');
$id = $base;
for ($n = 2; is_dir("$root/$id"); $n++) $id = "$base-$n";
if (!mkdir("$root/$id", 0755)) fail('could not make the folder', 500);

$meta['id'] = $id;
$meta['saved'] = gmdate('c');
$meta['bytes'] = $bytes;
file_put_contents("$root/$id/meta.json", json_encode($meta, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES) . "\n");
file_put_contents("$root/$id/note.txt", $note . "\n");
file_put_contents("$root/$id/status.json", json_encode(['state' => 'open']) . "\n");
foreach ($files as $name => $tmp) move_uploaded_file($tmp, "$root/$id/$name");
echo json_encode(['id' => $id, 'bytes' => $bytes]);
