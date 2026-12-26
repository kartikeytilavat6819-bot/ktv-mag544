#!/bin/bash
# Programme guide for Indian channels the provider has none for: open-epg.com's free India guide (rebuilt twice a day; they ask for one
# download a day). Started by ktv-cec.sh. The page writes the channel names it needs to epgwant, one per line (see guideName in app.js);
# this cuts the next 10 hours of just those out of the 19 MB file into epgfill.json. All in memory, at the lowest priority.
R=${1:-/ram/ktv}; URL=https://www.open-epg.com/files/india.xml.gz

cut_guide() { # < xml, $1 = names wanted
  TZ=UTC gawk -v wantfile="$1" '
  function name(s,  w, n, i, o) { # must match guideName in app.js
    s = tolower(s); sub(/\.in$/, "", s); gsub(/&amp;|&/, " and ", s); gsub(/[^a-z0-9]+/, " ", s)
    n = split(s, w, " "); o = ""
    for (i = 1; i <= n; i++) { if (w[i] ~ /^[0-9]+tv$/) sub(/tv$/, "", w[i]); if (w[i] !~ /^(fhd|uhd|hd|sd|4k|hevc|in|channel|tv)$/) o = o w[i] }
    return o }
  function attr(k,  a) { if (!match($0, k "=\"[^\"]*\"")) return ""; a = substr($0, RSTART, RLENGTH); sub(/^[^"]*"/, "", a); sub(/"$/, "", a); return a }
  function when(s,  t, o) { t = mktime(substr(s, 1, 4) " " substr(s, 5, 2) " " substr(s, 7, 2) " " substr(s, 9, 2) " " substr(s, 11, 2) " 0")
    o = substr(s, 16, 5); return t - (substr(o, 1, 1) == "-" ? -1 : 1) * (substr(o, 2, 2) * 3600 + substr(o, 4, 2) * 60) }
  function text(s) { gsub(/&lt;/, "<", s); gsub(/&gt;/, ">", s); gsub(/&quot;/, "\"", s); gsub(/&apos;|&#39;|&#039;/, "\047", s); gsub(/&amp;/, "\\&", s)
    gsub(/[\001-\037]/, " ", s); gsub(/\\/, "\\\\", s); gsub(/"/, "\\\"", s); return s }
  BEGIN { while ((getline l < wantfile) > 0) want[l] = 1; now = systime(); to = now + 36000 }
  /<channel / { if (match($0, /<display-name[^>]*>[^<]*/)) { n = substr($0, RSTART, RLENGTH); sub(/^[^>]*>/, "", n); n = name(n); if (n in want && !(n in used)) { id[attr("id")] = n; used[n] = 1 } } }
  /<programme / { c = attr("channel"); if (c in id) { e = when(attr("stop")); if (e > now) { s = when(attr("start"))
      if (s > 0 && s < to && match($0, /<title[^>]*>[^<]*/)) { t = substr($0, RSTART, RLENGTH); sub(/^[^>]*>/, "", t); k = id[c]
        out[k] = out[k] (out[k] == "" ? "" : ",") "[" s "," e ",\"" text(t) "\"]" } } } }
  END { printf "{\"t\":%d,\"p\":{", now; for (k in out) { printf "%s\"%s\":[%s]", x, k, out[k]; x = "," } print "}}" }'
}
[ "$2" = once ] && { gunzip -c $R/india.xml.gz | cut_guide $R/epgwant > $R/epgfill.json; exit; }

while :; do
  if [ -s $R/epgwant ]; then
    if [ -z "$(find $R/india.xml.gz -mmin -1200 2>/dev/null)" ] && [ -z "$(find $R/epgtry -mmin -60 2>/dev/null)" ]; then
      touch $R/epgtry
      curl -sfL -m 300 -o $R/india.tmp $URL && gunzip -t $R/india.tmp 2>/dev/null && mv $R/india.tmp $R/india.xml.gz && touch $R/india.xml.gz
      rm -f $R/india.tmp
    fi
    if [ -s $R/india.xml.gz ] && { [ -z "$(find $R/epgfill.json -mmin -120 2>/dev/null)" ] || [ $R/epgwant -nt $R/epgfill.json ] || [ $R/india.xml.gz -nt $R/epgfill.json ]; }; then
      gunzip -c $R/india.xml.gz | cut_guide $R/epgwant > $R/epgfill.tmp && mv $R/epgfill.tmp $R/epgfill.json
    fi
  fi
  sleep 60
done
