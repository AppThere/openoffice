/**************************************************************
 *
 * Licensed to the Apache Software Foundation (ASF) under one
 * or more contributor license agreements.  See the NOTICE file
 * distributed with this work for additional information
 * regarding copyright ownership.  The ASF licenses this file
 * to you under the Apache License, Version 2.0 (the
 * "License"); you may not use this file except in compliance
 * with the License.  You may obtain a copy of the License at
 *
 *   http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 * KIND, either express or implied.  See the License for the
 * specific language governing permissions and limitations
 * under the License.
 *
 *************************************************************/



// MARKER(update_precomp.py): autogen include statement, do not remove
#include "precompiled_sw.hxx"
#ifdef SW_DLLIMPLEMENTATION
#undef SW_DLLIMPLEMENTATION
#endif


#include <com/sun/star/text/XTextFieldsSupplier.hpp>
#include <com/sun/star/util/XRefreshable.hpp>
#include <com/sun/star/lang/XMultiServiceFactory.hpp>
#include <comphelper/processfactory.hxx>
#include <swtypes.hxx>
#include <labfmt.hxx>
#include <unotools.hxx>
#include <unoatxt.hxx>
#include <unomid.h>
#include <unoprnms.hxx>


using namespace ::com::sun::star;
using namespace ::com::sun::star::lang;
using namespace ::com::sun::star::container;
using namespace ::com::sun::star::uno;
using namespace ::comphelper;
using ::rtl::OUString;

#ifdef SW_PROP_NAME_STR
#undef SW_PROP_NAME_STR
#endif
#define SW_PROP_NAME_STR(nId) SwGetPropName((nId)).pName

/* -----------------08.07.99 15:15-------------------

 --------------------------------------------------*/
void SwVisitingCardPage::InitFrameControl()
{
	Link aLink(LINK(this, SwVisitingCardPage, FrameControlInitializedHdl));
	pExampleFrame = new SwOneExampleFrame( aExampleWIN,
									EX_SHOW_BUSINESS_CARDS, &aLink );

	uno::Reference< lang::XMultiServiceFactory >  xMgr =
											getProcessServiceFactory();
	//now the AutoText ListBoxes have to be filled

	uno::Reference< uno::XInterface >  xAText =
		xMgr->createInstance( C2U("com.sun.star.text.AutoTextContainer") );
	_xAutoText = uno::Reference< container::XNameAccess >(xAText, uno::UNO_QUERY);

	uno::Sequence<OUString> aNames = _xAutoText->getElementNames();
	const OUString* pGroups = aNames.getConstArray();
	OUString uTitleName( C2U(SW_PROP_NAME_STR(UNO_NAME_TITLE)) );

	for(sal_uInt16 i = 0; i < aNames.getLength(); i++)
	{
		uno::Any aGroup = _xAutoText->getByName(pGroups[i]);
        uno::Reference< text::XAutoTextGroup >  xGroup;
        aGroup >>= xGroup;
		uno::Reference< container::XIndexAccess >  xIdxAcc(xGroup, uno::UNO_QUERY);
        try
        {
            if(!xIdxAcc.is() || xIdxAcc->getCount())
            {
                uno::Reference< beans::XPropertySet >  xPrSet(xGroup, uno::UNO_QUERY);
                uno::Any aTitle = xPrSet->getPropertyValue( uTitleName );
                OUString uTitle;
                aTitle >>= uTitle;
                String sGroup(pGroups[i]);
                sal_uInt16 nEntry = aAutoTextGroupLB.InsertEntry(uTitle);
                aAutoTextGroupLB.SetEntryData(nEntry, new String(sGroup));
            }
        }
        catch(Exception&)
        {
        }
	}
	if(aAutoTextGroupLB.GetEntryCount())
	{
		if(LISTBOX_ENTRY_NOTFOUND == aAutoTextGroupLB.GetSelectEntryPos())
			aAutoTextGroupLB.SelectEntryPos(0);
		String sCurGroupName(
			*(String*)aAutoTextGroupLB.GetEntryData(aAutoTextGroupLB.GetSelectEntryPos()));
		if(_xAutoText->hasByName(sCurGroupName))
		{
			uno::Any aGroup = _xAutoText->getByName(sCurGroupName);
			try
			{
                uno::Reference< text::XAutoTextGroup >  xGroup;
                aGroup >>= xGroup;
				uno::Sequence< OUString > aBlockNames = xGroup->getElementNames();
				uno::Sequence< OUString > aTitles = xGroup->getTitles() ;

				SetUserData( aBlockNames.getLength(), aTitles.getConstArray(),
							aBlockNames.getConstArray() );
			}
			catch( uno::RuntimeException& )
			{
				// we'll be her if path settings were wrong
			}
		}
	}
}
/* -----------------01.10.99 13:19-------------------

 --------------------------------------------------*/
IMPL_LINK( SwVisitingCardPage, FrameControlInitializedHdl, void*, EMPTYARG )
{
	SvLBoxEntry* pSel = aAutoTextLB.FirstSelected();
	String sEntry;
	if( pSel )
		sEntry = *(String*)pSel->GetUserData();
	uno::Reference< text::XTextCursor > & xCrsr = pExampleFrame->GetTextCursor();
	OUString uEntry(sEntry);

    if(LISTBOX_ENTRY_NOTFOUND != aAutoTextGroupLB.GetSelectEntryPos())
    {
        String sGroup( *(String*)aAutoTextGroupLB.GetEntryData(
                                    aAutoTextGroupLB.GetSelectEntryPos() ) );
        uno::Any aGroup = _xAutoText->getByName(sGroup);
        uno::Reference< text::XAutoTextGroup >  xGroup;
        aGroup >>= xGroup;

        if( sEntry.Len() && xGroup->hasByName( uEntry ) )
        {
            uno::Any aEntry(xGroup->getByName(uEntry));
            uno::Reference< text::XAutoTextEntry >  xEntry;
            aEntry >>= xEntry;
            if(xEntry.is())
            {
                uno::Reference< text::XTextRange >  xRange(xCrsr, uno::UNO_QUERY);
                xEntry->applyTo(xRange);
            }
            UpdateFields();
        }
    }
	return 0;
}
/* -----------------22.07.99 11:06-------------------


