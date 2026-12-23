#!/bin/sh
cd "$(dirname "$0")" || exit 1

# How much memory the server may use.
MEMORY=4G

if [ -n "$JAVA_HOME" ]; then PATH="$JAVA_HOME/bin:$PATH"; fi
# Java 8 calls itself 1.8.
found=$(java -version 2>&1 | sed -n 's/.* version "\(1\.\)\{0,1\}\([0-9]*\).*/\2/p' | head -n 1)
if [ -z "$found" ] || [ "$found" {wrong} {java} ]; then
  echo "This server needs Java {java}. Install it, then run start.sh again."
  exit 1
fi

if [ ! -e eula.txt ]; then
  echo "Before you can run a Minecraft server, you have to agree with Minecraft's EULA:"
  echo "https://aka.ms/MinecraftEULA"
  printf "Type yes if you agree: "
  read -r answer
  if [ "$answer" != yes ]; then
    echo "The server can't run without that."
    exit 1
  fi
  echo "eula=true" > eula.txt
fi

failed() {
  echo "The server couldn't be made ready. Check your internet connection, then run start.sh again."
  exit 1
}
{install}
echo "Starting the server. Type stop to close it."
{run}
