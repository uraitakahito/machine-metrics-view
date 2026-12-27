#!/usr/bin/env bash
# repo の file の字に、読む人の環境や、ある人の手元を前提にした言い方と、ほかの道具の名が無いかを見る。
# machine-metrics-view はだれの環境でも動かせる物として公開するので、次を書かない:
# - 1 台を指す字（語の Mac。macOS は当てない）と、ある人の home の path（/Users/<名>）。
# - ほかの道具の名（下の NAMES。大文字と小文字は問わない）。machine-metrics-view は、それらと関わらずに動く物として作る。
#   読む先の Prometheus は、名を書く（並べない）。
# 製品の動く所は「machine-metrics-view を動かす環境」、127.0.0.1 の内外と、値を集める先は「host」と書く（見張りはしない。
# 見せる物が host の負荷そのものなので、「負荷」の言い回しを止める見張りは置かない）。
# 見る file は、既定では git が持つ file と、まだ git に入れていない file（.gitignore で外した物は見ない）のみな。ただし、
# .claude/ の下と CLAUDE.md（手元の道具の設定と決まり）と、この script（名を並べるので、必ず当たる）は見ない。
# 1 つでも当たれば、file と行を出して exit 1。見る file が無い時・読めない時も exit 1（黙って通さない）。
# 使い方: ci/check-wording.sh [path…]（path を渡すと、その file・folder の下の file だけを見る。試験は ci/test-check-wording.sh）
# macOS の bash（3.2）でも動く書き方にする。
set -euo pipefail

# ほかの道具の名（grep -E の形）。
NAMES='roster|pagetray|message[-_ ]?records|artifact[-_ ]?shelf|herdr|lightboard'

files=()
if [ "$#" -eq 0 ]; then
  root=$(cd "$(dirname "$0")/.." && pwd)
  cd "$root"
  while IFS= read -r -d '' f; do
    case "$f" in
      .claude/* | CLAUDE.md | ci/check-wording.sh) continue ;;
    esac
    # 消したが、まだ git から外していない file は見ない。
    [ -f "$f" ] && files+=("$f")
  done < <(git ls-files -z --cached --others --exclude-standard)
else
  while IFS= read -r -d '' f; do
    files+=("$f")
  done < <(find "$@" -type f -print0 | LC_ALL=C sort -z)
fi
if [ "${#files[@]}" -eq 0 ]; then
  echo "NG: 見る file が無い: $*" >&2
  exit 1
fi

# 当たれば行を出して exit 1。grep の終了コード: 0 = 当たった・1 = 当たらない・2 以上 = 読めない file などの誤り。
# -I は、binary の file を読み飛ばす。
deny() {
  local pattern=$1 why=$2 status=0
  grep -HnIiE "$pattern" "${files[@]}" >&2 || status=$?
  if [ "$status" -eq 0 ]; then
    echo "NG: ${why}（上の行）" >&2
    exit 1
  fi
  if [ "$status" -ne 1 ]; then
    echo "NG: 見る file を読めなかった（grep の終了コード ${status}）" >&2
    exit 1
  fi
}

# 語の Mac は、大文字と小文字を分けて見る（-i で macOS の mac を当てないよう、[Mm] と書かずに字を名指す）。
status=0
grep -HnIE '(^|[^A-Za-z])Mac([^A-Za-z]|$)|/Users/[A-Za-z]' "${files[@]}" >&2 || status=$?
if [ "$status" -eq 0 ]; then
  echo "NG: 1 台の環境やある人の手元を指す言い方がある（上の行）。「machine-metrics-view を動かす環境」「host」のように、どの環境でも通じる言い方にする" >&2
  exit 1
fi
if [ "$status" -ne 1 ]; then
  echo "NG: 見る file を読めなかった（grep の終了コード ${status}）" >&2
  exit 1
fi
deny "$NAMES" "ほかの道具の名がある。machine-metrics-view の file には書かない"
echo "ok: ${#files[@]} 個の file に、1 台の環境やある人の手元を指す言い方と、ほかの道具の名は無い"
