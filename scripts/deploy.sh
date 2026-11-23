#!/usr/bin/env bash
# Deploy deploy/compose.yaml (or $BRR_DEPLOY_COMPOSE) with uncloud. Before that, the operator key from
# $BRR_OPERATOR_KEY (.envrc) goes into the brr-data volume through the running container's stdin, so it
# never shows in argv or the container environment. Afterwards the brr images no container uses are
# deleted, except the newest unused one, kept for a rollback: every deploy builds a ~1.4 GB image.
set -euo pipefail
cd "$(dirname "$0")/../deploy"
host=${BRR_DEPLOY_SSH:-ssh.aresa.me}

if [ -z "${BRR_OPERATOR_KEY:-}" ]; then
  echo "BRR_OPERATOR_KEY is empty: run direnv allow (or source .envrc) in the repo first" >&2
  exit 1
fi

ssh -o BatchMode=yes "$host" '
  c=$(docker ps -q --filter label=uncloud.service.name=brr)
  if [ -z "$c" ]; then echo "no running brr container to write the operator key into" >&2; exit 1; fi
  docker exec -i "$c" sh -c "mkdir -p /data/config/brr && umask 077 && cat > /data/config/brr/operator.key.tmp && mv -f /data/config/brr/operator.key.tmp /data/config/brr/operator.key"
' <<<"$BRR_OPERATOR_KEY"

uc -c "${BRR_DEPLOY_CONTEXT:-default}" deploy -f "${BRR_DEPLOY_COMPOSE:-compose.yaml}" -y "$@"

ssh -o BatchMode=yes "$host" '
  used=$(docker ps -a --format "{{.Image}}" | sort -u)
  kept=""
  for image in $(docker images --format "{{.Repository}}:{{.Tag}}" | grep "^brr:" | sort -r); do
    echo "$used" | grep -qx "$image" && continue
    if [ -z "$kept" ]; then kept=$image; continue; fi
    docker rmi "$image"
  done
'
