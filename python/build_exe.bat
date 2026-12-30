@echo off
echo Building TriKey.exe (standalone Windows 11 binary)...
pip install pyinstaller
pyinstaller --noconsole --onefile --name TriKey main.py
echo Done! Output: dist\TriKey.exe
pause
