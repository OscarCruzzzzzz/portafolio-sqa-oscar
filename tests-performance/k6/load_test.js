// Prueba de carga: línea base del perfil operativo nominal.
//   N = 15 VUs, T = 1 s  →  tasa de llegada teórica λ = N / T = 15 req/s
// Umbrales obligatorios: P95 < 500 ms y errores HTTP < 1 %.
import { THRESHOLDS, transaccion } from './common.js';
export { setup } from './common.js';

export const options = {
  stages: [
    { duration: '30s', target: 15 }, // rampa de subida
    { duration: '2m', target: 15 },  // meseta nominal
    { duration: '15s', target: 0 },  // rampa de bajada
  ],
  thresholds: THRESHOLDS,
  summaryTrendStats: ['avg', 'med', 'p(90)', 'p(95)', 'p(99)', 'max'],
};

export default transaccion;
