#!/bin/sh
# Usage: examples.sh <output of the batch mode>...   prints the raw data in them: examples_java.txt
for file in "$@"; do
    echo "file $(basename "$file" .txt)"
    awk '{ sub(/\r$/, "") }
        /^\*+$/ { header = !header; n = 0; next }
        header { gsub(/^\*+|\*+$/, ""); title[++n] = $0; if (n == 2) { raw = title[1] !~ /LAMINATE INFORMATION|CLASSICAL/; if (raw) print "section " title[1] " | " title[2] } next }
        raw && NF' "$file"
done
