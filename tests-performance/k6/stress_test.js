// Prueba de estrés: escalones crecientes de VUs hasta el punto de quiebre.
// Los umbrales se evalúan pero no abortan la prueba: el objetivo es ver dónde
// y cómo se rompe el sistema.
import { THRESHOLDS, transaccion } from './common.js';
export { setup } from './common.js';

export const options = {
  stages: [
    { duration: '30s', target: 20 },
    { duration: '30s', target: 40 },
    { duration: '30s', target: 60 },
    { duration: '30s', target: 80 },
    { duration: '30s', target: 100 },
    { duration: '30s', target: 150 },
    { duration: '30s', target: 150 },
    { duration: '20s', target: 0 },
  ],
  thresholds: THRESHOLDS,
  summaryTrendStats: ['avg', 'med', 'p(90)', 'p(95)', 'p(99)', 'max'],
};

export default transaccion;
