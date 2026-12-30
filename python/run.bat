@echo off
title TriKey Win11
pythonw main.py
if errorlevel 1 (
    python main.py
)
