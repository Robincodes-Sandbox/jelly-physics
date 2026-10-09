<?php
// The bug report's notes (public/inspect/index.html): GET gives them all, POST {id, status, note} saves one. Kept in
// docs/inspect/notes.json, outside the web root, so they go into git with the work they answer.
$file = __DIR__ . '/../../docs/inspect/notes.json';
header('Content-Type: application/json');
$all = is_file($file) ? (json_decode(file_get_contents($file), true) ?: []) : [];
if ($_SERVER['REQUEST_METHOD'] === 'POST') {
    $in = json_decode(file_get_contents('php://input'), true);
    $id = is_array($in) ? preg_replace('/[^a-z0-9-]/', '', strtolower((string) ($in['id'] ?? ''))) : '';
    if ($id === '') {
        http_response_code(400);
        echo '{"error":"no id"}';
        exit;
    }
    $all[$id] = [
        'status' => substr((string) ($in['status'] ?? ''), 0, 20),
        'note' => substr((string) ($in['note'] ?? ''), 0, 20000),
        'at' => date('c'),
    ];
    if (!is_dir(dirname($file))) mkdir(dirname($file), 0755, true);
    ksort($all);
    file_put_contents($file, json_encode($all, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE) . "\n", LOCK_EX);
}
echo json_encode((object) $all);
