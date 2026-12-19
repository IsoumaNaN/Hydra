import { useEffect } from 'react';
import { CalculatorCard } from '../components/CalculatorCard';
import { ResultList } from '../components/ResultList';
import { SearchHeader } from '../components/SearchHeader';
import { useLauncherStore } from '../store/useLauncherStore';

export function RootSearchView() {
  const query = useLauncherStore((s) => s.query);
  const items = useLauncherStore((s) => s.items);
  const calculator = useLauncherStore((s) => s.calculator);
  const isLoading = useLauncherStore((s) => s.isLoading);
  const selectedIndex = useLauncherStore((s) => s.selectedIndex);
  const setSelectedIndex = useLauncherStore((s) => s.setSelectedIndex);
  const executeItemAction = useLauncherStore((s) => s.executeItemAction);
  const copyCalculatorAnswer = useLauncherStore((s) => s.copyCalculatorAnswer);
  const setActionsOpen = useLauncherStore((s) => s.setActionsOpen);
  const runSearch = useLauncherStore((s) => s.runSearch);

  useEffect(() => {
    if (items.length === 0 && !calculator && !isLoading) {
      void runSearch(query, 'root');
    }
    // Only kick off initial root population on mount
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const calcItemIndex = calculator
    ? items.findIndex((item) => item.providerId === 'calculator')
    : -1;

  const calcSelected =
    Boolean(calculator) &&
    (calcItemIndex !== -1
      ? selectedIndex === calcItemIndex
      : selectedIndex === -1);

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <SearchHeader scope="root" />

      <div className="hydra-scroll flex min-h-0 flex-1 flex-col">
        {calculator && (
          <CalculatorCard
            result={calculator}
            selected={calcSelected}
            onSelect={() => {
              setSelectedIndex(calcItemIndex !== -1 ? calcItemIndex : -1);
            }}
            onActivate={() => void copyCalculatorAnswer()}
          />
        )}

        <ResultList
          items={items}
          selectedIndex={selectedIndex}
          query={query}
          isLoading={isLoading}
          hasCalculator={Boolean(calculator)}
          hiddenIndex={calcItemIndex !== -1 ? calcItemIndex : undefined}
          onActivateItem={(item, index) => {
            setSelectedIndex(index);
            void executeItemAction(item, item.actions[0]);
          }}
          onContextMenuItem={(_item, index) => {
            setSelectedIndex(index);
            setActionsOpen(true);
          }}
        />
      </div>
    </div>
  );
}
