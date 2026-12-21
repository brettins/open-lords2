#!/usr/bin/env bash
# One rolling issue per nightly run (#231, #337): `issue.sh <title> red <body file>` opens it
# or comments on it, `issue.sh <title> green <body file>` comments and closes it if it is open.
# Run from a checkout of the repository, or with GH_REPO set. Exit 1 when a gh call fails.
set -u
TITLE=$1 VERDICT=$2 BODY=$3
command -v gh >/dev/null || exit 1
NUM=$(gh issue list --state open --search "\"$TITLE\" in:title" --json number,title \
  -q "[.[]|select(.title==\"$TITLE\")][0].number") || exit 1
if [ "$VERDICT" = green ]; then
  [ -n "$NUM" ] || exit 0
  gh issue comment "$NUM" --body-file "$BODY" >/dev/null || exit 1
  gh issue close "$NUM" >/dev/null || exit 1
  exit 0
fi
if [ -n "$NUM" ]; then
  gh issue comment "$NUM" --body-file "$BODY" >/dev/null || exit 1
  exit 0
fi
URL=$(gh issue create --title "$TITLE" --milestone "Tooling and later" --body-file "$BODY") || exit 1
NUM=${URL##*/}
IDS=$(gh api graphql -F owner='{owner}' -F name='{repo}' -F number="$NUM" \
  -f query='query($owner:String!,$name:String!,$number:Int!){repository(owner:$owner,name:$name){issue(number:$number){id} planningStatuses(first:20){nodes{id name}}}}' \
  -q '.data.repository|[.issue.id,(.planningStatuses.nodes[]|select(.name=="Todo")|.id)]|join(" ")' 2>/dev/null)
set -- $IDS
[ $# -eq 2 ] && gh api graphql -f query="mutation{setIssueStatus(input:{issueId:\"$1\",statusId:\"$2\"}){issue{id}}}" >/dev/null 2>&1
exit 0
