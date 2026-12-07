import unittest

from app_registry import APPS, DOCK, search


class ApplicationRegistryTests(unittest.TestCase):
    def test_unique_stable_shortcuts(self):
        self.assertEqual(len({item.name for item in APPS}), len(APPS))
        self.assertTrue(set(DOCK) <= {item.name for item in APPS})

    def test_search_and_category(self):
        self.assertEqual([item.name for item in search('tErM util')], ['Terminal'])
        self.assertEqual(search('terminal', 'System'), ())
        self.assertEqual([item.name for item in search('Files', 'Utilities')], ['Files'])

    def test_unavailable_apps_are_explicit(self):
        self.assertTrue(all(item.page == 'planned' for item in search('', 'Communications')))
