#!/usr/bin/env bash
# Aplica los 3 commits del portafolio sobre Trama_Matching_Service (commit dd92e2e)
# en una rama nueva, usando TU nombre y correo de git.
#   0001 feat(http)  capa REST con autenticación
#   0002 test(sqa)   pruebas de caja blanca + contrato HTTP; reloj fijo en Makefile/CI
#   0003 perf        optimización (el "después" de las pruebas de rendimiento)
# Uso (desde la raíz del repo):  bash auditoria-sqa/tests-performance/parches-sut/aplicar.sh
set -euo pipefail
DIR="$(cd "$(dirname "$0")" && pwd)"
RAMA="${1:-sqa-auditoria}"

if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
  echo "Hay cambios sin commit; los guardo en un stash para no mezclarlos."
  git stash push -m "wip antes de aplicar parches SQA"
fi
git switch -c "$RAMA"
for p in "$DIR"/000*.patch; do
  echo "→ $(basename "$p")"
  git apply --index "$p"
  n="$(basename "$p" | cut -c1-4)"
  git commit -q -F "$DIR/$n.mensaje.txt"
done
git log --oneline -4
echo "Listo. Para ver el 'antes': git switch --detach HEAD~1 (sin la optimización)."
