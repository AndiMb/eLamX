#!/bin/sh
# Usage: dump.sh <eLamX build cluster> <View3D cluster> <NetBeans platform> [arguments of Dump]
# Prints to stdout; $PROGRAM runs another program beside Dump.java. Needs a JDK 25 as $JAVA_HOME. See ../README.md.
set -e
here=$(cd "$(dirname "$0")" && pwd)
cluster=$1 view3d=$2 platform=$3
shift 3
case "$(uname -s)" in MINGW* | MSYS* | CYGWIN*) sep=";" ;; *) sep=":" ;; esac
cp="$cluster/modules/*$sep$view3d/modules/*$sep$view3d/modules/ext/*$sep$platform/lib/*$sep$platform/core/*$sep$platform/modules/*"
"$JAVA_HOME/bin/java" -Djava.awt.headless=true -Xlog:disable -cp "$cp" "$here/${PROGRAM:-Dump.java}" "$@"
