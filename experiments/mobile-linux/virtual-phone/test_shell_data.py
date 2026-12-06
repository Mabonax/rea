import tempfile
import unittest
from pathlib import Path
from shell_data import memory_info, cpu_sample, cpu_percent, list_home

class DataTests(unittest.TestCase):
    def test_memory(self):
        self.assertEqual(memory_info('MemTotal: 2048 kB\nMemAvailable: 512 kB'), (2048,1536))
        with self.assertRaises(ValueError):
            memory_info('MemTotal: 1 kB\nMemAvailable: 2 kB')
    def test_cpu(self):
        a = cpu_sample('cpu 10 0 10 80 0 0 0 0 9 9')
        b = cpu_sample('cpu 20 0 20 100 0 0 0 0 9 9')
        self.assertEqual(cpu_percent(a,b),50)
        self.assertIsNone(cpu_percent(b,a))
        self.assertIsNone(cpu_percent(None,a))
    def test_files(self):
        with tempfile.TemporaryDirectory() as root:
            home = Path(root)
            (home/'folder').mkdir()
            (home/'file').touch()
            (home/'.hidden').touch()
            (home/'link').symlink_to('/tmp', target_is_directory=True)
            rows, truncated = list_home(home)
            self.assertEqual(rows,[('folder',True,False),('file',False,False),('link',False,True)])
            self.assertFalse(truncated)
            for path in ('../','/tmp','link'):
                with self.assertRaises(ValueError):
                    list_home(home,path)
    def test_limit(self):
        with tempfile.TemporaryDirectory() as root:
            for i in range(201):
                (Path(root)/str(i)).touch()
            rows,truncated=list_home(root)
            self.assertEqual(len(rows),200)
            self.assertTrue(truncated)
