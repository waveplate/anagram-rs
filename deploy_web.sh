#!/usr/bin/env bash
set -euo pipefail

deploy_repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
deploy_web_dir="$deploy_repo_dir/web"
deploy_target=""
deploy_build=true
deploy_dry_run=false

usage() {
    cat <<'EOF'
Usage: ./deploy_web.sh [--dry-run] [--skip-build] USER@HOST:/path/to/site/

Build and upload the contents of web/ to the supplied SSH destination.

Options:
  --dry-run     Show which files rsync would upload without changing the server.
  --skip-build  Upload the existing web/ contents without rebuilding WASM first.
  -h, --help    Show this help text.

Remote files not present in web/ are preserved.
EOF
}

while (($# > 0)); do
    case "$1" in
        --dry-run)
            deploy_dry_run=true
            ;;
        --skip-build)
            deploy_build=false
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        -*)
            printf 'Unknown option: %s\n\n' "$1" >&2
            usage >&2
            exit 2
            ;;
        *)
            if [[ -n "$deploy_target" ]]; then
                usage >&2
                exit 2
            fi
            deploy_target="$1"
            ;;
    esac
    shift
done

if [[ "$deploy_target" != ?*:/?* ]]; then
    usage >&2
    exit 2
fi

if ! command -v rsync >/dev/null 2>&1; then
    printf 'Error: rsync is required but was not found in PATH.\n' >&2
    exit 1
fi

if "$deploy_build"; then
    "$deploy_repo_dir/build_wasm.sh" "$deploy_web_dir"
fi

deploy_rsync_args=(
    --archive
    --compress
    --human-readable
    --itemize-changes
    --info=progress2
    --exclude=/dict/google_10k_usa.txt
    --exclude=/dict/google_20k.txt
    --exclude=/dict/ukacd.txt
    --exclude=/dict/usa.txt
    --exclude=/dict/wordsbyfrequency.txt
)

if "$deploy_dry_run"; then
    deploy_rsync_args+=(--dry-run)
    printf '[dry run] '
fi
printf 'Uploading %s/ to %s\n' "$deploy_web_dir" "$deploy_target"

rsync "${deploy_rsync_args[@]}" -- "${deploy_web_dir}/" "$deploy_target"

if "$deploy_dry_run"; then
    printf 'Dry run complete; no remote files were changed.\n'
else
    printf 'Deploy complete: %s\n' "$deploy_target"
fi
