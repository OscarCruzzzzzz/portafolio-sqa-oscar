// Configuración y transacción comunes a load_test.js y stress_test.js.
// Perfil operativo: 90 % consultas de matches (GET), 10 % altas/actualizaciones
// de estudiantes (POST). Think time T = 1 s entre transacciones.
import http from 'k6/http';
import { check, sleep } from 'k6';

export const BASE_URL = __ENV.BASE_URL || 'http://localhost:8080';
export const TOKEN = __ENV.TOKEN || 'sqa-token';
export const THINK = Number(__ENV.THINK || 1);
export const POST_RATIO = Number(__ENV.POST_RATIO || 0.1);

const template = JSON.parse(open('./student_template.json'));
const params = {
  headers: { Authorization: `Bearer ${TOKEN}`, 'Content-Type': 'application/json' },
  timeout: '5s', // el cliente móvil abandona a los 5 s; cuenta como error
};

export const THRESHOLDS = {
  http_req_duration: ['p(95)<500'],
  http_req_failed: ['rate<0.01'],
  'checks{tipo:get}': ['rate>0.99'],
};

function randInt(min, max) {
  return Math.floor(Math.random() * (max - min + 1)) + min;
}

export function transaccion() {
  if (Math.random() < POST_RATIO) {
    const body = Object.assign({}, template, { id: randInt(2000, 9000) });
    const r = http.post(`${BASE_URL}/api/v1/students`, JSON.stringify(body),
      Object.assign({ tags: { name: 'POST /students', tipo: 'post' } }, params));
    check(r, { 'POST 201': (x) => x.status === 201 }, { tipo: 'post' });
  } else {
    const id = randInt(1, 1000);
    const r = http.get(`${BASE_URL}/api/v1/matches/${id}?limit=10`,
      Object.assign({ tags: { name: 'GET /matches/{id}', tipo: 'get' } }, params));
    check(r, {
      'GET 200': (x) => x.status === 200,
      'GET trae top_general': (x) => x.status === 200 && Array.isArray(x.json('top_general')),
    }, { tipo: 'get' });
  }
  sleep(THINK);
}

export function setup() {
  const r = http.get(`${BASE_URL}/health`);
  if (r.status !== 200) {
    throw new Error(`El SUT no responde en ${BASE_URL}/health (status ${r.status})`);
  }
}
